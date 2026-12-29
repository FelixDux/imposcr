#![crate_name = "imposclib"]
// Using [PyO3](https://pyo3.rs/), with [maturin](https://www.maturin.rs/) for distribution

use log::debug;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList};

use std::collections::HashMap;

mod dynamics;

#[pymodule]
fn imposclib(m: &Bound<'_, PyModule>) -> PyResult<()> {
    pyo3_log::init();

    m.add_class::<PropertyPair>()?;
    m.add_class::<ParameterProperties>()?;
    m.add_class::<PyImpact>()?;
    m.add_class::<IterationInputs>()?;
    m.add_class::<IterationOutputs>()?;
    
    m.add_function(wrap_pyfunction!(app_info, m)?)?;
    m.add_function(wrap_pyfunction!(symbol_properties, m)?)?;
    m.add_function(wrap_pyfunction!(group_properties, m)?)?;
    m.add_function(wrap_pyfunction!(iterate, m)?)?;
    m.add_function(wrap_pyfunction!(validate, m)?)?;

    Ok(())
}

#[pyfunction]
fn app_info() -> ParameterProperties {
    ParameterProperties::from(vec![("title", "Impact Oscillator"),("version", env!("CARGO_PKG_VERSION")), ("description", env!("CARGO_PKG_DESCRIPTION"))])
}

#[pyfunction]
fn symbol_properties() -> ParameterProperties {
    ParameterProperties::from(vec![("frequency", "ω"),("offset", "σ"), ("phi", "φ")])
}

#[pyfunction]
fn group_properties() -> ParameterProperties {
    ParameterProperties::from(vec![("frequency", "System parameters"), ("offset", "System parameters"), ("r", "System parameters"), ("phi", "Initial impact"), ("v", "Initial impact"), ("max_periods", "Control parameters"), ("num_iterations", "Control parameters"), ("num_points", "Control parameters")])
}

#[pyclass]
#[derive(Clone, Default, Debug)]
pub struct PropertyPair {
    parameter: String,
    property: String,
}

#[pymethods]
impl PropertyPair {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, [("Parameter", &self.parameter), ("Property", &self.property)])?.try_iter()
    }
}

impl From<(&str, &str)> for PropertyPair {
    fn from((parameter, property): (&str, &str)) -> PropertyPair {
        PropertyPair {
            parameter: String::from(parameter),
            property: String::from(property),
        }
    }
}

#[pyclass]
#[derive(Debug)]
pub struct ParameterProperties {
    properties: HashMap<String, PropertyPair>,
}

#[pymethods]
impl ParameterProperties {
    #[new]
    fn new() -> Self {
        Self::create()
    }

    fn __len__(&self) -> usize {
        self.properties.len()
    }

    fn __getitem__(&self, key: &str) -> PropertyPair {
        self.properties.get(key).cloned().unwrap_or_default()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, self.properties.values().cloned())?.try_iter()
    }
}

impl ParameterProperties {
    pub fn create() -> ParameterProperties
    {
        ParameterProperties
        {
            properties: HashMap::new(),
        }
    }

    fn add(&mut self, parameter: &str, property: &str) {
        self.properties.entry(String::from(parameter)).or_insert(PropertyPair::from((parameter, property)));
    }

    fn property(&self, parameter: &str) -> PropertyPair {
        self.properties.get(parameter).cloned().unwrap_or(PropertyPair::from((parameter, "")))
    }
}

impl From<Vec<(&str, &str)>> for ParameterProperties {
    fn from(records: Vec<(&str, &str)>) -> ParameterProperties {
        let mut properties = ParameterProperties::create();

        records.into_iter().for_each(|(parameter, property)| {properties.add(parameter, property);});

        properties
    }
}

use crate::dynamics::parameters::Parameters as Parameters;
use crate::dynamics::model_types::ParameterError as ParameterError;
use crate::dynamics::model_types::Phase as Phase;
use crate::dynamics::model_types::Velocity as Velocity;
use crate::dynamics::impact::SimpleImpact as SimpleImpact;
use crate::dynamics::impact_map::IterationResult as IterationResult;
use crate::dynamics::impact_map::ImpactMap as ImpactMap;

#[pyclass]
#[derive(Clone, Default, Debug, Copy)]
pub struct IterationInputs {
    frequency: f64,
    offset: f64,
    r: f64,
    max_periods: u32,
    phi: f64,
    v: f64,
    num_iterations: u32
}

#[pymethods]
impl IterationInputs {
    #[new]
    fn new(frequency: f64,
        offset: f64,
        r: f64,
        max_periods: u32,
        phi: f64,
        v: f64,
        num_iterations: u32) -> Self
    {
        IterationInputs { frequency, offset, r, max_periods, phi, v, num_iterations }
    }

    pub fn frequency(&self) -> f64 {
        self.frequency
    }

    pub fn offset(&self) -> f64 {
        self.offset
    }

    pub fn phi(&self) -> f64 {
        self.phi
    }

    pub fn r(&self) -> f64 {
        self.r
    }

    pub fn v(&self) -> f64 {
        self.v
    }

    pub fn max_periods(&self) -> u32 {
        self.max_periods
    }

    pub fn num_iterations(&self) -> u32 {
        self.num_iterations
    }
}

impl IterationInputs {
    fn get_parameters(&self) -> Result<Parameters, Vec<ParameterError>> {
        Parameters::new(self.frequency, self.offset, self.r, self.max_periods)
    }

    fn mapper(&self) -> Result<ImpactMap, Vec<ParameterError>> {
        match self.get_parameters() {
            Err(errors) => Err(errors),

            Ok(params) => Ok(ImpactMap::new(params))
        }
    }

    pub fn iterate(&self)-> Result<IterationResult, Vec<ParameterError>> {
        debug!("Calling iterate() on {:?}", self);
        let result = self.mapper()?.iterate_from_point(self.phi, self.v, self.num_iterations);

        Ok(result)
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct PyImpact {
	phase: Phase,
	velocity: Velocity
}

#[pymethods]
impl PyImpact {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, [("phase", self.phase), ("velocity", self.velocity)])?.try_iter()
    }

	pub fn phase(&self) -> Phase {
		self.phase
	}

	pub fn velocity(&self) -> Velocity {
		self.velocity
	}
}

impl From<SimpleImpact> for PyImpact {
    fn from(impact: SimpleImpact) -> PyImpact {
        PyImpact {
            phase: impact.phase(),
            velocity: impact.velocity(),
        }
    }
}

#[pyclass]
#[derive(Clone, Default)]
pub struct IterationOutputs {
	impacts: Vec<SimpleImpact>,

	long_excursions: bool
}

#[pymethods]
impl IterationOutputs {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    fn __len__(&self) -> usize {
        self.impacts.len()
    }

    fn __getitem__(&self, idx: isize) -> PyResult<PyImpact> {
        let from_start = if idx < 0 { idx + self.impacts.len() as isize } else { idx };

        usize::try_from(from_start).ok()
            .and_then(|idx| self.impacts.get(idx))
            .map(|&impact| PyImpact::from(impact))
            .ok_or_else(|| PyIndexError::new_err("Invalid index"))
    }

    /// Whether the search for an impact was abandoned at any point because it exceeded the
    /// maximum number of forcing periods
    fn long_excursions(&self) -> bool {
        self.long_excursions
    }
}

impl From<&IterationResult> for IterationOutputs {
    fn from(result: &IterationResult) -> IterationOutputs {
        IterationOutputs {
            long_excursions: result.has_long_excursions(),
            impacts: result.trajectory().iter().map(|&impact| impact.get_simple_impact()).collect()
        }
    }
}

#[pyfunction]
fn iterate(py: Python<'_>, inputs: &IterationInputs) -> PyResult<IterationOutputs> {
    // The calculation does not use any Python objects, so let other Python threads run
    py.detach(|| inputs.iterate().map(|result| IterationOutputs::from(&result)))
        .map_err(parameter_errors_to_py)
}

fn parameter_errors_to_py(errors: Vec<ParameterError>) -> PyErr {
    let messages: Vec<String> = errors.iter().map(|error| error.to_string()).collect();

    PyValueError::new_err(messages.join("; "))
}

#[pyfunction]
fn validate(inputs: Py<IterationInputs>) -> Py<IterationInputs> {
    inputs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_access_parameter_properties() {
        let properties = ParameterProperties::from(vec![("frequency", "ω")]);
        assert_eq!(properties.property("frequency").property, String::from("ω"));
        assert_eq!(properties.property("period").property, String::from(""));
    }

    #[test]
    fn can_run_to_completion() {
        let inputs = IterationInputs{
            frequency: 4.85,
            offset: -0.1,
            r: 0.8,
            max_periods: 100,
            phi: 0.0,
            v: 0.0,
            num_iterations: 1000
        };
        
        let result = IterationOutputs::from(&inputs.iterate().unwrap());

        let n = u32::try_from(result.impacts.len()).unwrap();

        assert_eq!(inputs.num_iterations+1, n);
    }
}
