import threading

import pytest
from adapters import iterate_impacts, parameter_info, validate_iter_inputs, IterationInputs, IterationOutputs

@pytest.mark.parametrize("inputs", [
    {
        'frequency': 1.2,
        'offset': -0.7,
        'r': 0.1,
        'max_periods': 58,
        'phi': 0.1,
        'v': 1.1,
        'num_iterations': 35},
])
def test_validate_iter_inputs(inputs):
    iteration_inputs = IterationInputs(**inputs)
    result = validate_iter_inputs(iteration_inputs)

    for key, value in inputs.items():
        assert hasattr(result, key)
        assert getattr(result, key)() == value
    

@pytest.mark.parametrize('input', ["garbage",12, 37.5])
def test_parameter_info_not_valid(input):
    assert parameter_info(input) is None

@pytest.mark.parametrize(('category', 'expected'), [
    ("symbols", [{"Parameter":"offset","Property":"σ"},
    
    {"Parameter":"phi","Property":"φ"}, 
    {"Parameter":"frequency","Property":"ω"}]),
    ("groups", [{"Parameter":"frequency","Property":"System parameters"},
    {"Parameter":"offset","Property":"System parameters"},
    {"Parameter":"r","Property":"System parameters"},
    {"Parameter":"phi","Property":"Initial impact"},
    {"Parameter":"v","Property":"Initial impact"},
    {"Parameter":"max_periods","Property":"Control parameters"},
    {"Parameter":"num_iterations","Property":"Control parameters"},
    {"Parameter":"num_points","Property":"Control parameters"}]),
    ("garbage", None)
])
def test_parameter_info_valid(category, expected):
    info = parameter_info(category)
    if expected is None:
        assert info == expected
    else:
        assert "Properties" in info

        properties = info["Properties"]
        
        for element in expected:
            assert element in properties

        for element in properties:
            assert element in expected

def iteration_inputs(**overrides):
    inputs = {'frequency': 2.8, 'offset': 0.0, 'r': 0.8, 'max_periods': 100,
        'phi': 0.5, 'v': 0.0, 'num_iterations': 3}
    return IterationInputs(**{**inputs, **overrides})

def test_iterate_impacts_rejects_invalid_parameters():
    with pytest.raises(ValueError, match="resonant.*; .*coefficient of restitution"):
        iterate_impacts(iteration_inputs(frequency=1.0, r=1.2))

def test_iteration_outputs_indexing():
    outputs = iterate_impacts(iteration_inputs())
    size = len(outputs)

    assert outputs[-1].phase() == outputs[size - 1].phase()
    assert outputs[-size].phase() == outputs[0].phase()

    for index in (size, -size - 1, -size - 2):
        with pytest.raises(IndexError):
            outputs[index]

@pytest.mark.parametrize('index', [0, -1])
def test_empty_iteration_outputs_indexing(index):
    with pytest.raises(IndexError):
        IterationOutputs()[index]

def test_iterate_impacts_does_not_block_other_threads():
    ticks = 0
    finished = threading.Event()

    def tick():
        nonlocal ticks
        while not finished.wait(0.001):
            ticks += 1

    thread = threading.Thread(target=tick)
    thread.start()

    try:
        ticks_before = ticks
        iterate_impacts(iteration_inputs(num_iterations=200000))
        ticks_during = ticks - ticks_before
    finally:
        finished.set()
        thread.join()

    assert ticks_during > 5

@pytest.mark.parametrize(('offset', 'expected'), [(0.0, False), (0.5, True)])
def test_long_excursions(offset, expected):
    outputs = iterate_impacts(iteration_inputs(offset=offset, num_iterations=5000))

    assert outputs.long_excursions() == expected
