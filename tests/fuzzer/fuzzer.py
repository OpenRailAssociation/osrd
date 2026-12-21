import datetime
import json
import math
import os
import random
import time
from collections import defaultdict
from collections.abc import Iterable
from dataclasses import dataclass, field
from enum import Enum, IntEnum
from functools import cache
from pathlib import Path
from typing import Any, TypeVar

from osrd_schemas.switch_type import builtin_node_types
from requests import Response, Session, Timeout

# TODO: we may want to use more qualified imports
import conftest
from tests.scenario import Scenario

_TIMEOUT = 15

# The public regression test suite expects "small_infra".
# Regression tests can still be generated with a private infra,
# but it can't be part of this repository.
_INFRA_ID = os.environ.get("FUZZER_INFRA_ID")
_INFRA_NAME = os.environ.get("FUZZER_INFRA_NAME", default="small_infra")

# Consistent rolling stock is useful for regression testing, otherwise set None for randomness (manual).
_ROLLING_STOCK_NAME = os.environ.get("FUZZER_ROLLING_STOCK_NAME", "fast_rolling_stock")

_EDITOAST_URL = os.environ.get("FUZZER_EDITOAST_URL", "http://127.0.0.1:8090/")

_FORCED_OP_STOPS = os.environ.get("FUZZER_FORCED_OP_STOPS")

_SEED = os.environ.get("FUZZER_SEED")

_N_TESTS = int(os.environ.get("FUZZER_N_TESTS", "100"))


"""
Generates random tests, running pathfinding + simulations on random paths.
Usage: `FUZZER_FORCED_OP_STOPS=path/to/forced_op_stops.json FUZZER_INFRA_ID=19 FUZZER_ROLLING_STOCK_NAME=Thomas FUZZER_SEED=42 FUZZER_N_TESTS=10 uv run python -m fuzzer.fuzzer`
"""

EXPECTED_VALID_STDCM_RESULTS = {
    "success",
    "path_not_found",
    "preprocessing_simulation_error",
}


def run(
    editoast_url: str,
    scenario: Scenario,
    session: Session,
    rolling_stock_name: str | None,
    scenario_ttl: int = 20,
    n_test: int = 1000,
    log_folder: Path | None = None,
    seed: int | None = None,
):
    """
    Runs every test
    :param editoast_url: url to reach the editoast api
    :param scenario: scenario to use for the tests
    :param session: session used for the tests
    :param scenario_ttl: number of tests to run before a scenario reset
    :param n_test: number of tests to run
    :param log_folder: (optional) path to a folder to log errors in
    :param seed: first seed, incremented by 1 for each individual test
    :param rolling_stock_name: rolling stock to use, random if None
    """
    print("loading infra")
    infra_graph = _make_graph(editoast_url, scenario.infra, session)
    forced_op_stops = get_forced_op_stops(_FORCED_OP_STOPS)
    # The prelude allows us to keep track of path/schedule requests sent so far,
    # so we can easily reproduce the current state.
    prelude = []
    seed = seed or random.randint(0, 2**32)
    for i in range(n_test):
        print("seed:", seed)
        random.seed(seed)
        time.sleep(0.1)

        try:
            rs_name = (
                _get_random_rolling_stock(editoast_url, session).name
                if rolling_stock_name is None
                else rolling_stock_name
            )
            _run_test(
                infra_graph,
                editoast_url,
                scenario,
                session,
                prelude,
                rs_name,
                forced_op_stops,
            )
        except Exception as e:
            if log_folder is None:
                raise
            else:
                print(e)
                log_folder.mkdir(exist_ok=True)
                with open(str(log_folder / f"{i}.json"), "w") as f:
                    print(
                        json.dumps(
                            e.args[0], indent=4, default=lambda o: "<not serializable>"
                        ),
                        file=f,
                    )

        # Let's reset the scenario (empty timetable) so we can keep a
        # manageable/reproducible state.
        if seed % scenario_ttl == 0:
            scenario = _reset_timetable(editoast_url, scenario, session)
            prelude = []

        seed += 1


def get_forced_op_stops(forced_op_stops_file: str | None) -> list[Any]:
    forced_op_stops = []
    if (forced_op_stops_file is not None) and (forced_op_stops_file.strip() != ""):
        with Path(forced_op_stops_file).open() as forced_stops_file:
            # hoping for a simple valid list
            forced_op_stops = json.load(forced_stops_file)
    # if it's a dict, search for "forced_op_stops" key (like in core input payload)
    if isinstance(forced_op_stops, dict) and "forced_op_stops" in forced_op_stops:
        forced_op_stops = forced_op_stops["forced_op_stops"]

    if not isinstance(forced_op_stops, list):
        print("Did not find a valid forced OP stop list in file")
        forced_op_stops = []

    if isinstance(forced_op_stops, list):
        print(f"Using {len(forced_op_stops)} forced OP stops")

    return forced_op_stops


def get_infra(editoast_url: str, infra_name: str, session: Session) -> int:
    """
    Returns the ID corresponding to the infra name, if available.
    :return: ID the infra
    """
    # TODO: we may want a generic pages handler, if we keep adding queries
    page = 1
    while page is not None:
        r = session.get(editoast_url + "infra/", params={"page": page})
        if r.status_code // 100 != 2:
            raise RuntimeError(f"Infra error {r.status_code}: {r.content}")
        rjson = r.json()
        for infra in rjson["results"]:
            if infra["name"] == infra_name:
                return infra["id"]
        page = rjson.get("next")
    raise ValueError(f"Unable to find infra {infra_name}")


def create_scenario(editoast_url: str, infra_id: int, session: Session) -> Scenario:
    # Create the timetable
    r = _raise_if_error(
        _post_with_timeout(
            session, editoast_url + "/timetable/", json={"type": "CALENDAR"}
        )
    )
    timetable_id = r.json()["id"]
    r = _raise_if_error(
        _post_with_timeout(
            session,
            editoast_url + "/timetable/",
            json={
                "is_train_schedule_set": True,
                "catalog_entry_id": None,
                "name": None,
                "published": False,
                "description": "",
                "type": "CALENDAR",
            },
        )
    )
    train_schedule_set_id = r.json()["id"]
    _raise_if_error(
        _put_with_timeout(
            session,
            editoast_url + f"/timetable/{timetable_id}/inners/",
            json={"inner_timetable_ids": [train_schedule_set_id]},
        )
    )
    return Scenario(-1, -1, -1, infra_id, timetable_id, train_schedule_set_id)


class _FailedTest(Exception):
    pass


class _ErrorType(str, Enum):
    SCHEDULE = "SCHEDULE"
    RESULT = "RESULT"
    STDCM = "STDCM"


class _Endpoint(IntEnum):
    BEGIN = 0
    END = 1

    def opposite(self):
        return _Endpoint.END if self == _Endpoint.BEGIN else _Endpoint.BEGIN


@dataclass(eq=True, frozen=True)
class _TrackEndpoint:
    track: str
    endpoint: _Endpoint

    @staticmethod
    def from_dict(obj: dict[str, str]) -> "_TrackEndpoint":
        return _TrackEndpoint(
            obj["track"], _Endpoint(_Endpoint._member_map_[obj["endpoint"]])
        )


@dataclass
class _InfraGraph:
    RJSInfra: dict
    tracks: dict[str, dict] = field(default_factory=dict)
    links: dict[_TrackEndpoint, list[_TrackEndpoint]] = field(
        default_factory=lambda: defaultdict(list)
    )

    def link(self, a: _TrackEndpoint, b: _TrackEndpoint):
        self.links[a].append(b)
        self.links[b].append(a)


@dataclass
class _RollingStock:
    name: str
    id: int
    max_speed: float
    mass: float
    length: float


U = TypeVar("U")


def _make_error(
    error_type: _ErrorType,
    response: Response,
    infra_id: int,
    **kwargs,
):
    """
    Generate an error in a format that can be logged in a json and integrated in the test suite
    """
    error = "" if response.content is None else response.content.decode("utf-8")
    raise _FailedTest(
        {
            "error_type": error_type.value,
            "code": response.status_code,
            "error": error,
            "infra_id": infra_id,
            **kwargs,
        }
    )


def get_stdcm_completed_data(r: Response) -> dict | None:
    """
    Parse the streamed stdcm response, returns the data of the "completed" event (None if missing)
    """
    for line in r.iter_lines():
        if not line:
            continue
        event = json.loads(line)
        if event.get("event") == "completed":
            return event["data"]
    return None


def _run_test(
    infra: _InfraGraph,
    editoast_url: str,
    scenario: Scenario,
    session: Session,
    prelude: list,
    rolling_stock_name: str,
    forced_op_stops: list[Any],
):
    """
    Runs a single random test
    :param infra: infra graph
    :param editoast_url: Api url
    :param scenario: Scenario to use for the test
    :param prelude: path/schedule requests sent so far
    :param rolling_stock_name: rolling stock to use (use _get_random_rolling_stock() if necessary)
    """
    rolling_stock = _get_rolling_stock(editoast_url, rolling_stock_name, session)
    path = _make_valid_path(infra)

    if random.randint(0, 1) == 1:
        _test_new_train(
            editoast_url,
            session,
            scenario,
            rolling_stock.name,
            path,
            prelude,
        )
    else:
        _test_stdcm(
            editoast_url,
            session,
            scenario,
            rolling_stock.id,
            path,
            forced_op_stops,
            prelude,
        )


def _test_new_train(
    editoast_url: str,
    session: Session,
    scenario: Scenario,
    rolling_stock_name: str,
    path: list[tuple[str, float]],
    prelude: list,
):
    """
    Try to create a new train on the given path.
    """
    print("testing new train")
    schedule_payload = _make_payload_schedule(path, rolling_stock_name)
    r = _post_with_timeout(
        session,
        editoast_url + f"/timetable/{scenario.train_schedule_set}/train_schedules/",
        json=schedule_payload,
    )
    if r.status_code // 100 != 2:
        _make_error(
            _ErrorType.SCHEDULE,
            r,
            scenario.infra,
            schedule_payload=schedule_payload,
        )

    sim_id = r.json()[0]["id"]
    r = _get_with_timeout(
        session,
        editoast_url
        + f"/train_schedules/{sim_id}/simulation/?infra_id={scenario.infra}",
    )
    if r.status_code // 100 != 2 or r.json().get("status", "") != "success":
        if r.json().get("status") == "pathfinding_failed":
            print("ignore: pathfinding failed")
            return

        _make_error(
            _ErrorType.RESULT,
            r,
            scenario.infra,
            schedule_payload=schedule_payload,
        )
    prelude.append({"schedule_payload": schedule_payload})
    print("test PASSED")


def _test_stdcm(
    editoast_url: str,
    session: Session,
    scenario: Scenario,
    rolling_stock: int,
    path: list[tuple[str, float]],
    forced_op_stops: list[Any],
    prelude: list,
):
    """
    Try to run an STDCM search on the given path.
    Not finding a path isn't considered as an error.
    """
    print("testing stdcm")
    stdcm_payload = _make_stdcm_payload(path, rolling_stock, forced_op_stops)
    r = _post_with_timeout(
        session,
        editoast_url + f"/timetable/{scenario.timetable}/stdcm/?infra={scenario.infra}",
        json=stdcm_payload,
    )
    if r.status_code // 100 != 2:
        _make_error(
            _ErrorType.STDCM,
            r,
            scenario.infra,
            stdcm_payload=stdcm_payload,
            prelude=prelude,
        )
    data = get_stdcm_completed_data(r)
    if data is None or data.get("status") not in EXPECTED_VALID_STDCM_RESULTS:
        print(f"test FAILED: {None if data is None else data.get('status')}")
        _make_error(
            _ErrorType.STDCM,
            r,
            scenario.infra,
            stdcm_payload=stdcm_payload,
            prelude=prelude,
            error=data or "stream ended without a 'completed' event",
        )
    else:
        print(f"test PASSED: {data['status']}")


def _make_stdcm_payload(
    path: list[tuple[str, float]],
    rolling_stock: int,
    forced_op_stops: list[Any],
) -> dict:
    """
    Creates a payload for an STDCM request
    """

    steps = [_convert_stop_stdcm(stop) for stop in path]

    res = {
        "start_time": datetime.datetime.fromtimestamp(
            _make_random_time() / 1000, tz=datetime.UTC
        ).isoformat(),
        "maximum_departure_delay": random.randint(0, 3_600_000 * 4),
        "maximum_run_time": random.randint(3_600_000 * 5, 3_600_000 * 10),
        "time_gap_before": random.randint(0, 600_000),
        "time_gap_after": random.randint(0, 600_000),
        "steps": steps,
        "comfort": "STANDARD",
        "margin": "0%",
        "consist_schedule": {
            "boundaries": [],
            "values": [
                {
                    "rolling_stock_id": rolling_stock,
                }
            ],
        },
        "forced_op_stops": forced_op_stops,
    }
    res["steps"][-1]["duration"] = 1  # Force a stop at the end
    allowance_value = _make_random_margin_value()
    if random.randint(0, 2) == 0:
        res["standard_allowance"] = allowance_value
    return res


@cache
def _get_rolling_stock(
    editoast_url: str, rolling_stock_name: str, session: Session
) -> _RollingStock:
    rs = conftest.get_rolling_stock(session, editoast_url, rolling_stock_name)
    return _RollingStock(
        rs["name"],
        rs["id"],
        rs["max_speed"],
        rs["mass"],
        rs["length"],
    )


def _get_random_rolling_stock(editoast_url: str, session: Session) -> _RollingStock:
    """
    Returns a random rolling stock ID
    :return: ID of a valid rolling stock
    """
    # TODO: we may want to check more pages, for more randomness
    r = _get_with_timeout(session, editoast_url + "light_rolling_stock/")
    if r.status_code // 100 != 2:
        raise RuntimeError(f"Rolling stock error {r.status_code}: {r.content}")
    stocks = r.json()["results"]
    rolling_stock = random.choice(stocks)
    return _RollingStock(
        rolling_stock["name"],
        rolling_stock["id"],
        rolling_stock["max_speed"],
        rolling_stock["mass"],
        rolling_stock["length"],
    )


def _make_graph(editoast_url: str, infra_id: int, session: Session) -> _InfraGraph:
    """
    Makes a graph from the infra
    """
    url = editoast_url + f"infra/{infra_id}/railjson/"
    r = _get_with_timeout(session, url)
    infra = r.json()
    graph = _InfraGraph(infra)

    for track in infra["track_sections"]:
        graph.tracks[track["id"]] = track

    for switch in infra["switches"]:
        switch_type = builtin_node_types()[switch["switch_type"]]
        for group in switch_type["groups"].values():
            for pair in group:
                src = _TrackEndpoint.from_dict(switch["ports"][pair["src"]])
                dst = _TrackEndpoint.from_dict(switch["ports"][pair["dst"]])
                graph.link(src, dst)
    return graph


def _random_set_element(s: Iterable[U]) -> U:
    """
    Picks a random element in an iterable
    """
    return random.choice(list(s))


def _make_steps_on_track(
    track: dict, endpoint: _Endpoint, number: float
) -> list[float]:
    """
    Generates a random list of steps on a route
    :return: Iterable of (edge id, edge offset, offset from the start)
    """
    res = []
    while random.random() < number:
        number -= 1.0
        res.append(random.random() * track["length"])
    res.sort()
    if endpoint == _Endpoint.BEGIN:
        res.reverse()
    return res


def _make_path(infra: _InfraGraph) -> tuple[list[tuple[str, float]], float]:
    """
    Generates a path in the infra following the route graph. The path may only have a single element
    :param infra: infra
    :return: List of (edge id, offset)
    """
    res = []
    seen_track_sections = set()
    track_id = _random_set_element(infra.tracks.keys())
    endpoint = _Endpoint(random.randint(0, 1))
    tmp_path_length = 0
    total_path_length = 0
    while random.randint(0, 15) != 0:
        track = infra.tracks[track_id]
        if track_id in seen_track_sections:
            break
        seen_track_sections.add(track_id)

        chance = 2 if len(res) == 0 else 0.5
        new_steps = _make_steps_on_track(track, endpoint, chance)
        for track_offset in new_steps:
            res.append((track_id, track_offset))

        # compute path length
        if len(new_steps) == 2:
            # First track (we got two new initial steps)
            total_path_length = abs(new_steps[1] - new_steps[0])
            tmp_path_length = new_steps[1]
            if endpoint == _Endpoint.END:
                tmp_path_length = track["length"] - new_steps[1]
        elif len(new_steps) == 1:
            # A new step
            total_path_length += tmp_path_length
            if endpoint == _Endpoint.END:
                total_path_length += new_steps[0]
                tmp_path_length = track["length"] - new_steps[0]
            else:
                total_path_length += track["length"] - new_steps[0]
                tmp_path_length = new_steps[0]
        else:
            tmp_path_length += track["length"]

        # Find next track
        neighbors: list[_TrackEndpoint] = infra.links[
            _TrackEndpoint(track_id, endpoint)
        ]
        if len(neighbors) == 0:
            break
        neighbor: _TrackEndpoint = _random_set_element(neighbors)
        track_id = neighbor.track
        endpoint = neighbor.endpoint.opposite()

    return res, total_path_length


def _make_valid_path(infra: _InfraGraph) -> list[tuple[str, float]]:
    """
    Generates a path with at least two steps
    :param infra: infra graph
    :return: List of (edge id, offset) and path_length
    """
    while True:
        path, path_length = _make_path(infra)
        if len(path) > 1 and path_length > 0:
            return path


def _convert_stop_stdcm(stop: tuple[str, float]) -> dict:
    """
    Converts a stop to be in the stdcm payload
    :param stop: (track, offset)
    """
    track_section, offset = stop
    duration = None if random.randint(0, 1) == 0 else _to_ms(random.random() * 1_000)
    return {
        "duration": duration,
        "pathfinding_item": {
            "location": {
                "type": "track_offset",
                "track": track_section,
                "offset": _to_mm(offset),
            },
            "can_backtrack": not duration is None,
        },
    }


def _convert_stop(stop: tuple[str, float], i: int) -> dict:
    """
    Converts a stop to be in the schedule payload
    :param stop: (track, offset)
    :param i: index of the stop, included as an id
    """
    track_section, offset = stop
    return {
        "location": {
            "type": "track_offset",
            "track": track_section,
            "offset": _to_mm(offset),
        },
        "key": str(i),
    }


def _reset_timetable(
    editoast_url: str, scenario: Scenario, session: Session
) -> Scenario:
    """Deletes the current timetable and creates a new one."""
    # Delete the current timetable
    _raise_if_error(
        _delete_with_timeout(
            session, editoast_url + f"/timetable/{scenario.timetable}/"
        )
    )

    # Create a timetable
    r = _raise_if_error(
        _post_with_timeout(
            session, editoast_url + "/timetable/", json={"type": "CALENDAR"}
        )
    )
    timetable_id = r.json()["id"]
    r = _raise_if_error(
        _post_with_timeout(
            session,
            editoast_url + "/timetable/",
            json={
                "is_train_schedule_set": True,
                "catalog_entry_id": None,
                "name": None,
                "published": False,
                "description": "",
                "type": "CALENDAR",
            },
        )
    )
    train_schedule_set_id = r.json()["id"]
    _raise_if_error(
        _put_with_timeout(
            session,
            editoast_url + f"/timetable/{timetable_id}/inners/",
            json={"inner_timetable_ids": [train_schedule_set_id]},
        )
    )
    return Scenario(
        scenario.project,
        scenario.op_study,
        scenario.scenario,
        scenario.infra,
        timetable_id,
        train_schedule_set_id,
    )


def _make_random_margin_value() -> str:
    if random.randint(0, 2) == 0:
        return f"{random.randint(0, 20)}%"
    return f"{random.randint(0, 7)}min/100km"


def _make_random_margins(n_steps: int) -> dict:
    transitions = []
    i = 1
    while i < n_steps - 3:
        if random.randint(0, 3) == 0:
            transitions.append(str(i + 1))
            i += 2  # Avoids constraints on very short ranges
    return {
        "boundaries": transitions,
        "values": [_make_random_margin_value() for _ in range(len(transitions) + 1)],
    }


def _make_payload_schedule(
    path: list[tuple[str, float]],
    rolling_stock: str,
) -> list:
    """
    Makes the payload for the simulation
    :param path: path id
    :param rolling_stock: rolling stock id
    :return: payload
    """
    return [
        {
            "comfort": "STANDARD",
            "path": [_convert_stop(stop, i) for i, stop in enumerate(path)],
            "initial_speed": 0,
            "labels": [],
            "constraint_distribution": random.choice(["STANDARD", "MARECO"]),
            "margins": _make_random_margins(len(path)),
            "options": {"use_electrical_profiles": False},
            "rolling_stock_name": rolling_stock,
            "schedule": [],
            "speed_limit_tag": None,
            "start_time": _make_random_time(),
            "train_name": "fuzzer_train",
        }
    ]


def _make_random_time():
    """
    Generate a random offset from epoch in ms. All values will be within the same 24h
    """
    start = datetime.datetime(
        year=2024, month=1, day=1, tzinfo=datetime.UTC
    )  # Arbitrary date
    date = start + datetime.timedelta(seconds=(random.randint(0, 3600 * 24)))
    return int(date.timestamp() * 1000)


def _delete_with_timeout(session: Session, *args, **kwargs) -> Response:
    return _request_with_timeout("delete", session, *args, **kwargs)


def _post_with_timeout(session: Session, *args, **kwargs) -> Response:
    return _request_with_timeout("post", session, *args, **kwargs)


def _put_with_timeout(session: Session, *args, **kwargs) -> Response:
    return _request_with_timeout("put", session, *args, **kwargs)


def _get_with_timeout(session: Session, *args, **kwargs) -> Response:
    return _request_with_timeout("get", session, *args, **kwargs)


def _request_with_timeout(
    request_type: str, session: Session, *args, **kwargs
) -> Response:
    """
    Run a post or get request, catching timeout exceptions to return a 500
    """
    try:
        if request_type == "post":
            return session.post(*args, timeout=_TIMEOUT, **kwargs)
        elif request_type == "get":
            return session.get(*args, timeout=_TIMEOUT, **kwargs)
        elif request_type == "delete":
            return session.delete(*args, timeout=_TIMEOUT, **kwargs)
        elif request_type == "put":
            return session.put(*args, timeout=_TIMEOUT, **kwargs)
        else:
            raise ValueError(f"Unsupported request type {request_type}")
    except Timeout:
        res = Response()
        res.status_code = 500
        return res


def _raise_if_error(response: Response) -> Response:
    """
    Similar to response.raise_for_status(), but includes the response content in the message
    """
    if response.status_code // 100 != 2:
        raise RuntimeError(
            f"status code: {response.status_code}, content: {response.content.decode('UTF-8')}"
        )
    return response


def _to_mm(distance: float) -> int:
    return math.floor(distance * 1_000)


_to_ms = _to_mm


if __name__ == "__main__":
    main_session = conftest.session_no_fixture()
    main_infra_id = (
        int(_INFRA_ID)
        if _INFRA_ID is not None
        else get_infra(_EDITOAST_URL, _INFRA_NAME, main_session)
    )
    new_scenario = create_scenario(_EDITOAST_URL, main_infra_id, main_session)
    if _ROLLING_STOCK_NAME == "fast_rolling_stock":
        try:
            _get_rolling_stock(_EDITOAST_URL, _ROLLING_STOCK_NAME, main_session)
        except ValueError:
            conftest.create_rolling_stock(
                main_session,
                conftest.FAST_ROLLING_STOCK_JSON_PATH,
                test_rolling_stocks=None,
            )
    run(
        _EDITOAST_URL,
        new_scenario,
        main_session,
        scenario_ttl=20,
        n_test=_N_TESTS,
        log_folder=Path(__file__).parent / "errors",
        rolling_stock_name=_ROLLING_STOCK_NAME,
        seed=int(_SEED) if _SEED is not None else None,
    )
