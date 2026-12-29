use super::forcing_phase::PhaseConverter;
use super::model_types::{Coefficient, Distance, Frequency, ParameterError};

#[derive(Debug, Copy, Clone)]
pub struct Parameters {
    forcing_frequency: Frequency,
    coefficient_of_restitution: Coefficient,
    obstacle_offset: Distance,
    gamma: Coefficient,
    maximum_periods: u32, // maximum forcing periods to detect impact
    converter: PhaseConverter,
}

impl Parameters {
    pub fn new(
        frequency: Frequency,
        offset: Distance,
        r: Coefficient,
        max_periods: u32,
    ) -> Result<Parameters, Vec<ParameterError>> {
        let mut error_list: Vec<ParameterError> = vec![];

        let converter_result = PhaseConverter::new(frequency);

        if let Err(error) = converter_result {
            error_list.push(error);
        }

        if frequency == 1.0 {
            error_list.push(ParameterError::ResonantForcingFrequency { frequency });
        }

        if 1.0 < r {
            error_list.push(ParameterError::LargeCoefficientOfRestitution { coefficient: r });
        }

        if 0.0 > r {
            error_list.push(ParameterError::NegativeCoefficientOfRestitution { coefficient: r });
        }

        if max_periods == 0 {
            error_list.push(ParameterError::ZeroMaximumPeriods);
        }

        if !error_list.is_empty() {
            return Err(error_list);
        }

        Ok(Parameters {
            forcing_frequency: frequency,
            obstacle_offset: offset,
            coefficient_of_restitution: r,
            maximum_periods: max_periods,
            gamma: 1.0 / (1.0 - frequency.powi(2)),
            converter: converter_result.unwrap(),
        })
    }

    pub fn forcing_frequency(&self) -> Frequency {
        self.forcing_frequency
    }

    pub fn coefficient_of_restitution(&self) -> Coefficient {
        self.coefficient_of_restitution
    }

    pub fn obstacle_offset(&self) -> Distance {
        self.obstacle_offset
    }

    pub fn gamma(&self) -> Coefficient {
        self.gamma
    }

    pub fn maximum_periods(&self) -> u32 {
        self.maximum_periods
    }

    pub fn converter(&self) -> PhaseConverter {
        self.converter
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct ParameterErrorTest {
        forcing_frequency: Frequency,
        coefficient_of_restitution: Coefficient,
        obstacle_offset: Distance,
        maximum_periods: u32,
        expected_errors: usize,
    }

    #[test]
    fn test_parameter_errors() {
        let parameter_error_tests = vec![
            ParameterErrorTest {
                forcing_frequency: 2.8,
                coefficient_of_restitution: 0.0,
                obstacle_offset: 0.1,
                maximum_periods: 100,
                expected_errors: 0,
            },
            ParameterErrorTest {
                forcing_frequency: 2.8,
                coefficient_of_restitution: 0.0,
                obstacle_offset: 0.1,
                maximum_periods: 0,
                expected_errors: 1,
            },
            ParameterErrorTest {
                forcing_frequency: -2.8,
                coefficient_of_restitution: 0.8,
                obstacle_offset: 0.1,
                maximum_periods: 100,
                expected_errors: 1,
            },
            ParameterErrorTest {
                forcing_frequency: 2.8,
                coefficient_of_restitution: 0.8,
                obstacle_offset: -0.1,
                maximum_periods: 100,
                expected_errors: 0,
            },
            ParameterErrorTest {
                forcing_frequency: 2.8,
                coefficient_of_restitution: -0.5,
                obstacle_offset: 0.1,
                maximum_periods: 100,
                expected_errors: 1,
            },
            ParameterErrorTest {
                forcing_frequency: 0.0,
                coefficient_of_restitution: 2.3,
                obstacle_offset: 0.1,
                maximum_periods: 100,
                expected_errors: 2,
            },
            ParameterErrorTest {
                forcing_frequency: 1.0,
                coefficient_of_restitution: 1.2,
                obstacle_offset: -0.1,
                maximum_periods: 0,
                expected_errors: 3,
            },
        ];

        for data in parameter_error_tests.iter() {
            let result = Parameters::new(
                data.forcing_frequency,
                data.obstacle_offset,
                data.coefficient_of_restitution,
                data.maximum_periods,
            );

            if data.expected_errors == 0 {
                assert!(result.is_ok());
            } else {
                let errors = result.unwrap_err();

                assert_eq!(errors.len(), data.expected_errors);
            }
        }
    }

    #[test]
    fn test_correct_values() {
        let parameters = Parameters::new(3.0, 0.0, 0.8, 100).unwrap();

        assert_eq!(parameters.forcing_frequency(), 3.0);
        assert_eq!(parameters.obstacle_offset(), 0.0);
        assert_eq!(parameters.coefficient_of_restitution(), 0.8);
        assert_eq!(parameters.maximum_periods(), 100);
        assert_eq!(parameters.gamma(), -0.125)
    }
}
