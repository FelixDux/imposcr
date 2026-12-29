//
// Time evolution of the system from one impact to the next
//
use super::forcing_phase::PhaseConverter;
use super::impact::{Impact, ImpactGenerator};
use super::model_types::{Coefficient, Distance, Time, Velocity};
use super::parameters::Parameters;
use super::sticking::Sticking;

#[derive(Debug, Copy, Clone)]
pub struct StateOfMotion {
    // 	State and phase variables for the motion between impacts
    time: Time,
    displacement: Distance,
    velocity: Velocity,
}

impl StateOfMotion {
    pub fn time(&self) -> Time {
        self.time
    }

    pub fn displacement(&self) -> Distance {
        self.displacement
    }

    pub fn velocity(&self) -> Velocity {
        self.velocity
    }

    pub fn constrain(&self, offset: Distance) -> StateOfMotion {
        StateOfMotion {
            displacement: if offset < self.displacement {
                offset
            } else {
                self.displacement
            },
            ..*self
        }
    }
}

#[derive(Debug)]
pub struct LongExcursionChecker {
    period: Time,
    from_time: Time,
    maximum_periods: u32,
}

impl LongExcursionChecker {
    fn new(
        maximum_periods: u32,
        converter: PhaseConverter,
        from_time: Time,
    ) -> LongExcursionChecker {
        LongExcursionChecker {
            period: converter.period(),
            from_time,
            maximum_periods,
        }
    }

    pub fn check(&self, time: Time) -> bool {
        time - self.from_time > (self.maximum_periods as f64) * self.period
    }
}

#[derive(Debug)]
pub struct MotionAtTime {
    // Coefficients for time evolution of the system from one impact to the next
    parameters: Parameters,
    impact_time: Time,
    cos_coefficient: Coefficient,
    sin_coefficient: Coefficient,
    long_excursion_checker: LongExcursionChecker,
}

impl MotionAtTime {
    fn new(parameters: Parameters, impact: Impact) -> MotionAtTime {
        let cos_coefficient = parameters.obstacle_offset()
            - parameters.gamma() * (parameters.forcing_frequency() * impact.time()).cos();

        let sin_coefficient = -(parameters.coefficient_of_restitution() * impact.velocity())
            + parameters.forcing_frequency()
                * parameters.gamma()
                * (parameters.forcing_frequency() * impact.time()).sin();

        MotionAtTime {
            parameters,
            impact_time: impact.time(),
            cos_coefficient,
            sin_coefficient,
            long_excursion_checker: LongExcursionChecker::new(
                parameters.maximum_periods(),
                parameters.converter(),
                impact.time(),
            ),
        }
    }

    pub fn state(&self, time: Time) -> StateOfMotion {
        let lambda = time - self.impact_time;

        let cos_lambda = lambda.cos();
        let sin_lambda = lambda.sin();

        StateOfMotion {
            time,
            displacement: self.cos_coefficient * cos_lambda
                + self.sin_coefficient * sin_lambda
                + self.parameters.gamma() * (time * self.parameters.forcing_frequency()).cos(),
            velocity: self.sin_coefficient * cos_lambda
                - self.cos_coefficient * sin_lambda
                - self.parameters.forcing_frequency()
                    * self.parameters.gamma()
                    * (time * self.parameters.forcing_frequency()).sin(),
        }
    }

    pub fn constrained_state(&self, time: Time) -> StateOfMotion {
        self.state(time)
            .constrain(self.parameters.obstacle_offset())
    }
}

#[derive(Debug, Copy, Clone)]
pub struct MotionGenerator {
    parameters: Parameters,
}

impl MotionGenerator {
    fn new(parameters: Parameters) -> MotionGenerator {
        MotionGenerator { parameters }
    }

    pub fn generate(&self, impact: Impact) -> MotionAtTime {
        MotionAtTime::new(self.parameters, impact)
    }

    pub fn parameters(&self) -> Parameters {
        self.parameters
    }
}

#[derive(Debug, Copy, Clone)]
pub struct SearchParameters {
    initial_step_size: Time,
    minimum_step_size: Time,
}

impl SearchParameters {
    fn new(initial_step_size: Time, minimum_step_size: Time) -> SearchParameters {
        SearchParameters {
            initial_step_size,
            minimum_step_size,
        }
    }

    pub fn default() -> SearchParameters {
        SearchParameters {
            initial_step_size: 0.1,
            minimum_step_size: 0.000001,
        }
    }
}

#[derive(Debug, Copy, Clone)]
pub struct MotionBetweenImpacts {
    //
    // Generates a trajectory from one impact to the next
    //
    motion_generator: MotionGenerator,
    impact_generator: ImpactGenerator,
    sticking: Sticking,
    search: SearchParameters,
    offset: Distance,
}

impl MotionBetweenImpacts {
    pub fn new(parameters: Parameters) -> MotionBetweenImpacts {
        let sticking = Sticking::new(parameters);

        MotionBetweenImpacts {
            motion_generator: MotionGenerator::new(parameters),
            impact_generator: ImpactGenerator::new(parameters.converter()),
            sticking,
            search: SearchParameters::default(),
            offset: parameters.obstacle_offset(),
        }
    }

    pub fn motion(&self, impact: Impact) -> MotionAtTime {
        self.motion_generator.generate(impact)
    }

    pub fn next_impact(&self, impact: Impact) -> NextImpactResult {
        let mut result = NextImpactResult::new(self, impact);

        // NextImpactResult accounts for sticking in the initial impact
        let initial_state = result.last();

        let motion_model = self.motion_generator.generate(
            self.impact_generator
                .generate(initial_state.time, initial_state.velocity),
        );

        // March forward until the obstacle is crossed, so that the next impact lies between
        // `before` (a physical, i.e. non-penetrating, time) and `after`. The search never goes
        // back past the initial impact, where the motion model has no physical meaning.
        let mut before = initial_state.time;
        let mut after = before + self.search.initial_step_size;

        loop {
            let state = motion_model.state(after);

            if state.displacement > self.offset {
                break;
            }

            result.grow(state);

            if motion_model.long_excursion_checker.check(after) {
                return result;
            }

            before = after;
            after += self.search.initial_step_size;
        }

        // Bisect to locate the impact
        while after - before > self.search.minimum_step_size {
            let midpoint = 0.5 * (before + after);
            let state = motion_model.state(midpoint);

            if state.displacement > self.offset {
                after = midpoint;
            } else {
                result.grow(state);
                before = midpoint;
            }
        }

        // If the flight is too short for the search to resolve, the last state is still rebounding.
        // An impact cannot have negative velocity, so treat the mass as having come to rest.
        let last_state = result.last();

        if last_state.velocity < 0.0 {
            result.grow(StateOfMotion {
                velocity: 0.0,
                ..last_state
            });
        }

        result.found_impact = true;

        result
    }

    pub fn generator(&self) -> MotionGenerator {
        self.motion_generator
    }

    pub fn sticking(&self) -> Sticking {
        self.sticking
    }
}

pub struct NextImpactResult {
    motion: Vec<StateOfMotion>,
    found_impact: bool,
}

impl NextImpactResult {
    fn new(motion: &MotionBetweenImpacts, impact: Impact) -> NextImpactResult {
        let mut trajectory: Vec<StateOfMotion> = vec![];

        trajectory.push(StateOfMotion {
            time: impact.time(),
            displacement: motion.offset,
            velocity: impact.velocity(),
        });

        let release_impact = motion.sticking.check_impact(impact);

        if release_impact.new_impact() {
            trajectory.push(StateOfMotion {
                time: release_impact.impact().time(),
                displacement: motion.offset,
                velocity: release_impact.impact().velocity(),
            })
        }

        NextImpactResult {
            motion: trajectory,
            found_impact: false,
        }
    }

    pub fn grow(&mut self, state: StateOfMotion) {
        self.motion.push(state);
    }

    pub fn last(&self) -> StateOfMotion {
        *self.motion.last().unwrap()
    }

    pub fn found_impact(&self) -> bool {
        self.found_impact
    }
}

#[cfg(test)]
mod tests {
    use super::super::impact::ImpactGenerator;
    use super::*;

    #[test]
    fn test_motion_at_time() {
        let parameters = Parameters::new(2.8, 0.0, 0.8, 100).unwrap();

        let motion_generator = MotionGenerator::new(parameters);

        let impact_generator = ImpactGenerator::new(parameters.converter());

        let motion = motion_generator.generate(impact_generator.generate(0.0, 1.0));

        let state = motion.state(0.0);

        assert_eq!(state.displacement, 0.0);
        assert_eq!(state.velocity, -0.8);
    }

    #[test]
    fn test_long_excursions() {
        let maximum_periods = 100u32;
        let converter = PhaseConverter::new(4.85).unwrap();
        let checker = LongExcursionChecker::new(maximum_periods, converter, 0.0);

        let good_time = (maximum_periods - 1) as Time * converter.period();
        let bad_time = (maximum_periods + 1) as Time * converter.period();

        assert!(!checker.check(good_time));
        assert!(checker.check(bad_time));
    }

    #[test]
    fn test_next_impact() {
        let parameters = Parameters::new(4.85, -0.1, 0.8, 100).unwrap();

        let motion_generator = MotionBetweenImpacts::new(parameters);

        let impact_generator = ImpactGenerator::new(parameters.converter());

        let impact_result = motion_generator.next_impact(impact_generator.generate(0.0, 0.0));

        assert!(impact_result.found_impact);
    }

    #[test]
    fn test_next_impact_after_short_flight_is_not_in_the_past() {
        // The flight is much shorter than the initial search step
        let parameters = Parameters::new(2.8, 0.0, 0.8, 100).unwrap();
        let motion = MotionBetweenImpacts::new(parameters);
        let impact_generator = ImpactGenerator::new(parameters.converter());

        let time = 0.02;
        let velocity = 0.01;

        let result = motion.next_impact(impact_generator.generate(time, velocity));

        // For a short flight the acceleration is approximately constant
        let acceleration = (2.8 * time).cos();
        let expected = time + 2.0 * 0.8 * velocity / acceleration;

        assert!(result.found_impact());
        assert!((result.last().time() - expected).abs() < 1e-4);
    }
}
