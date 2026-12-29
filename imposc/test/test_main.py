from fastapi.testclient import TestClient
import pytest

from main import app

client = TestClient(app)

def get_response_for_test(path, params=None):
    response = client.get(path, params=params)
    
    return response.json(), response.status_code

def test_read_main():
    response = client.get("/")
    assert response.status_code == 200

@pytest.mark.parametrize(('category', 'status', 'response_json'), [
    ("symbols", 200, {"Properties":[{"Parameter":"frequency","Property":"ω"},
    {"Parameter":"offset","Property":"σ"},{"Parameter":"phi","Property":"φ"}]}),
    ("groups", 200, {"Properties":[{"Parameter":"frequency","Property":"System parameters"},
    {"Parameter":"offset","Property":"System parameters"},
    {"Parameter":"r","Property":"System parameters"},
    {"Parameter":"phi","Property":"Initial impact"},
    {"Parameter":"v","Property":"Initial impact"},
    {"Parameter":"max_periods","Property":"Control parameters"},
    {"Parameter":"num_iterations","Property":"Control parameters"},
    {"Parameter":"num_points","Property":"Control parameters"}]}),
])
def test_read_parameter_info(category, status, response_json):

    json, actual_status = get_response_for_test(f"/api/parameter-info/{category}")

    assert actual_status == status
    
    assert "Properties" in json

    body = json["Properties"]
        
    for element in response_json["Properties"]:
        assert element in body, f"Element {element} not found in response "

    for element in body:
        assert element in response_json["Properties"], f"Unexpected element {element} found in response "

@pytest.mark.parametrize(('category', 'status', 'response_json'), [("garbage", 404, {"detail": "Parameter info category not found"})
])
def test_read_parameter_info_bad_path(category, status, response_json):
    json, actual_status = get_response_for_test(f"/api/parameter-info/{category}")

    assert actual_status == status
    assert json == response_json

def test_get_impact_iteration():
    params = {"frequency": 2.0,
    "offset": 0.0,
    "r": 0.8,
    "max_periods": 100,
    "phi": 0.0,
    "v": 0.0,
    "num_iterations": 2}
    json, actual_status = get_response_for_test("/api/iteration/data", params)
    assert actual_status == 200, f"{json}"
    assert json
    # assert len(json) == 2

@pytest.mark.parametrize('endpoint', ["data", "image"])
def test_resonant_frequency_is_a_client_error(endpoint):
    json, actual_status = get_response_for_test(f"/api/iteration/{endpoint}?frequency=1")

    assert actual_status == 422
    assert "resonant" in json["detail"]

def test_get_iteration_image(tmp_path, monkeypatch):
    # The image is written to the current directory
    monkeypatch.chdir(tmp_path)

    response = client.get("/api/iteration/image", params={"num_iterations": 10})

    assert response.status_code == 200
    assert response.headers["content-type"] == "image/png"
    assert response.content.startswith(b"\x89PNG")
