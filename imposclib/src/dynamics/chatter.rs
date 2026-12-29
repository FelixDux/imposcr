use super::impact::Impact;
use super::model_types::{Time, Velocity};
use super::parameters::Parameters;
use super::sticking::Sticking;

pub struct ChatterResult {
    is_chatter: bool,
    accumulation_impact: Impact,
}

impl ChatterResult {
    pub fn is_chatter(&self) -> bool {
        self.is_chatter
    }

    pub fn accumulation_impact(&self) -> Impact {
        self.accumulation_impact
    }
}

pub struct ChatterChecker {
    // Detects and numerically approximates 'Chatter', which is when an infinite sequence of impact.Impacts accumulates
    // in a finite time on a 'sticking' impact. It is the analogue in this system to a real-world situation in
    // which the mass judders against the stop. To handle it numerically it is necessary to detect when it is
    // happening and then extrapolate forward to the accumulation point.
    velocity_threshold: Velocity,
    count_threshold: u32,
    sticking: Sticking,
    parameters: Parameters,
    can_chatter: bool,
    impact_count: u32,
}

impl ChatterChecker {
    pub fn new(
        parameters: Parameters,
        velocity_threshold: Velocity,
        count_threshold: u32,
    ) -> ChatterChecker {
        let can_chatter = parameters.coefficient_of_restitution() < 1.0
            && parameters.coefficient_of_restitution() >= 0.0;

        ChatterChecker {
            velocity_threshold,
            count_threshold,
            impact_count: 0,
            can_chatter,
            sticking: Sticking::new(parameters),
            parameters,
        }
    }

    fn accumulation_time(&self, impact: Impact) -> Time {
        // Close to the obstacle the acceleration towards it is approximately constant, so each flight
        // lasts 2rv/acceleration and successive flight times form a geometric series with ratio r.
        if self.can_chatter {
            let r = self.parameters.coefficient_of_restitution();
            let acceleration = (impact.time() * self.parameters.forcing_frequency()).cos()
                - self.parameters.obstacle_offset();

            // Without acceleration towards the obstacle the impacts do not accumulate
            if acceleration > 0.0 {
                return impact.time() + 2.0 * r * impact.velocity() / ((1.0 - r) * acceleration);
            }
        }

        impact.time()
    }

    pub fn check(&mut self, impact: Impact) -> ChatterResult {
        if self.can_chatter && impact.velocity() < self.velocity_threshold {
            self.impact_count += 1;
            if self.impact_count > self.count_threshold {
                self.impact_count = 0;
                let new_time = self.accumulation_time(impact);

                if self.sticking.time_sticks(new_time) {
                    return ChatterResult {
                        is_chatter: true,
                        accumulation_impact: self.sticking.generate(new_time),
                    };
                }
            }
        } else {
            // Only consecutive low-velocity impacts count towards chatter
            self.impact_count = 0;
        }

        ChatterResult {
            is_chatter: false,
            accumulation_impact: impact,
        }
    }

    pub fn default(parameters: Parameters) -> ChatterChecker {
        ChatterChecker::new(parameters, 0.05, 10)
    }

    pub fn sticking(&self) -> &Sticking {
        &self.sticking
    }
}

#[cfg(test)]
mod tests {
    use super::super::impact::ImpactGenerator;
    use super::super::motion::MotionBetweenImpacts;
    use super::*;

    #[test]
    fn test_accumulation_time_matches_iterated_impacts() {
        for &(frequency, offset, r) in &[(2.8, 0.0, 0.8), (2.8, -0.3, 0.5), (4.85, -0.1, 0.6)] {
            let parameters = Parameters::new(frequency, offset, r, 100).unwrap();
            let motion = MotionBetweenImpacts::new(parameters);
            let generator = ImpactGenerator::new(parameters.converter());

            let initial = generator.generate(0.02, 0.01);
            let mut impact = initial;

            while impact.velocity() > 1e-4 {
                let state = motion.next_impact(impact).last();
                impact = generator.generate(state.time(), state.velocity());
            }

            let accumulation_time = ChatterChecker::default(parameters).accumulation_time(initial);

            assert!((accumulation_time - impact.time()).abs() < 1e-3);
        }
    }

    #[test]
    fn test_only_consecutive_slow_impacts_are_chatter() {
        let parameters = Parameters::new(2.8, 0.0, 0.8, 100).unwrap();
        let generator = ImpactGenerator::new(parameters.converter());
        let slow = generator.generate(0.02, 0.01);
        let fast = generator.generate(0.02, 1.0);

        let mut checker = ChatterChecker::new(parameters, 0.05, 2);

        assert!(!checker.check(slow).is_chatter());
        assert!(!checker.check(slow).is_chatter());
        assert!(!checker.check(fast).is_chatter());
        assert!(!checker.check(slow).is_chatter());
        assert!(!checker.check(slow).is_chatter());
        assert!(checker.check(slow).is_chatter());
    }
}
