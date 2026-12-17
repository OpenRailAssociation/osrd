import datetime
import json
import os
import random
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from requests import Session

import conftest
from fuzzer.fuzzer import (
    EXPECTED_VALID_STDCM_RESULTS,
    _get_random_rolling_stock,
    _get_rolling_stock,
    _random_set_element,
    _RollingStock,
    _to_ms,
    get_forced_op_stops,
    get_infra,
    get_stdcm_completed_data,
)
from tests.scenario import Scenario

_TIMEOUT = 300

_EDITOAST_URL = os.environ.get("FUZZER_EDITOAST_URL", "http://127.0.0.1:8090/")
_INFRA_NAME = os.environ.get("FUZZER_INFRA_NAME", default="France")
_INFRA_ID = os.environ.get("FUZZER_INFRA_ID")
_TIMETABLE_ID = int(os.environ.get("FUZZER_TIMETABLE_ID", "0"))
_TRAIN_SCHEDULE_SET_ID = int(os.environ.get("FUZZER_TRAIN_SCHEDULE_SET_ID", "0"))
_FORCED_OP_STOPS = os.environ.get("FUZZER_FORCED_OP_STOPS")
_SEED = os.environ.get("FUZZER_SEED")
_N_TESTS = int(os.environ.get("FUZZER_N_TESTS", "10000"))

"""
Generates random stdcm requests on a single infra + fixed timetable.
Much lighter than `fuzzer.py`, but can't generate regression tests.
Inputs that can't directly be set in the (non-debug) STDCM UI are fixed.

This isn't automatically run anywhere, it's only used by hand for more convenient
testing. May not always be up-to-date.

Note: on an imported infra and timetables, tests take a while.

Usage: `FUZZER_FORCED_OP_STOPS=path/to/forced_op_stops.json FUZZER_INFRA_ID=19 FUZZER_TIMETABLE_ID=802 FUZZER_SEED=42 FUZZER_N_TESTS=10 uv run python -m fuzzer.fuzzer_stdcm_single_timetable`
"""


@dataclass
class STDCMException(Exception):
    error: str | dict
    status_code: int | None = None
    payload: dict | None = None
    trace_id: str | None = None


@dataclass
class TimetableTimeRange:
    start: datetime.datetime
    end: datetime.datetime

    def make_random_time(self) -> str:
        delta = (self.end - self.start).seconds
        date = self.start + datetime.timedelta(seconds=(random.randint(0, delta)))
        return date.isoformat()


def run(
    editoast_url: str,
    towed_rs: list[int] | None,
    scenario: Scenario,
    session: Session,
    n_test: int = 1000,
    log_folder: Path | None = None,
    seed: int | None = None,
    rolling_stock_name: str | None = None,
):
    """
    Run the given number of tests, logging errors in the given folder as json files
    """
    if towed_rs is None:
        towed_rs = _get_towed_rolling_stock_ids(session, editoast_url)
    timetable_range = _build_timetable_range(editoast_url, scenario, session)
    seed = seed or random.randint(0, 2**32)
    op_list = list(_make_op_list(editoast_url, scenario.infra, session))
    forced_op_stops = get_forced_op_stops(_FORCED_OP_STOPS)
    for i in range(n_test):
        seed += 1
        print("seed:", seed)
        random.seed(seed)
        try:
            _test_stdcm(
                editoast_url,
                op_list,
                scenario,
                timetable_range,
                session,
                towed_rs,
                forced_op_stops,
                rolling_stock_name,
            )
        except STDCMException as e:
            if log_folder is None:
                raise
            else:
                print(e.error)
                log_folder.mkdir(exist_ok=True)
                with open(str(log_folder / f"{i}.json"), "w") as f:
                    print(
                        json.dumps(
                            {
                                "error": e.error,
                                "payload": e.payload,
                                "trace_id": e.trace_id,
                                "status_code": e.status_code,
                            },
                            indent=4,
                            default=lambda o: "<not serializable>",
                        ),
                        file=f,
                    )


def _get_train_ids(
    editoast_url: str, scenario: Scenario, session: Session
) -> list[int]:
    """
    Fetch all the train IDs in the scenario
    """
    page = 1
    res = []
    while page is not None:
        r = session.get(
            f"{editoast_url}/timetable/{scenario.timetable}/train_schedules/?page={page}"
        )
        r.raise_for_status()
        parsed = r.json()
        for schedule in parsed["results"]:
            res.append(schedule["id"])
        page = parsed.get("next")
    return res


def _build_timetable_range(
    editoast_url, scenario, session: Session
) -> TimetableTimeRange:
    """
    Build the (approximate) range in which the timetable contains trains
    """
    print("building timetable time range")
    train_ids = _get_train_ids(editoast_url, scenario, session)
    train_ids = random.sample(train_ids, min(100, len(train_ids)))
    train_times = []
    for train_id in train_ids:
        r = session.get(f"{editoast_url}/train_schedules/{train_id}")
        r.raise_for_status()
        start_time = datetime.datetime.fromtimestamp(
            r.json()["start_time"] / 1000, tz=datetime.UTC
        )
        train_times.append(start_time)
    if not train_times:
        t = datetime.datetime(year=2024, month=1, day=1, tzinfo=datetime.UTC)
        return TimetableTimeRange(
            start=t,
            end=t,
        )
    else:
        return TimetableTimeRange(
            start=min(train_times), end=max(train_times) + datetime.timedelta(hours=3)
        )


def _make_op_list(editoast_url, infra, session: Session) -> Iterable[str]:
    print("loading infra to generate op list")
    url = editoast_url + f"infra/{infra}/railjson/"
    r = session.get(url)
    infra = r.json()
    for op in infra["operational_points"]:
        yield op["id"]


def _test_stdcm(
    editoast_url: str,
    op_list: list[str],
    scenario: Scenario,
    timetable_range: TimetableTimeRange,
    session: Session,
    towed_rs: list[int],
    forced_op_stops: list[Any],
    rolling_stock_name: str | None = None,
):
    """
    Run a single test instance
    """
    stdcm_payload = None
    trace_id = None
    try:
        rolling_stock = (
            _get_rolling_stock(editoast_url, rolling_stock_name, session)
            if rolling_stock_name is not None
            else _get_random_rolling_stock(editoast_url, session)
        )
        stdcm_payload = _make_stdcm_payload(
            op_list, rolling_stock, timetable_range, towed_rs, forced_op_stops
        )
        r = session.post(
            editoast_url
            + f"/timetable/{scenario.timetable}/stdcm/?infra={scenario.infra}",
            json=stdcm_payload,
            timeout=_TIMEOUT,
        )
        trace_parent = r.headers.get("traceparent")
        trace_id = trace_parent.split("-")[1] if trace_parent else None
        if r.status_code // 100 != 2:
            is_json = "application/json" in r.headers.get("Content-Type", "")
            if is_json:
                content = r.json()
                if content["type"].startswith("editoast:stdcm:InvalidConsist"):
                    print("invalid consist, ignoring")
                    return
            raise STDCMException(
                error=r.json() if is_json else str(r.content),
                status_code=r.status_code,
                trace_id=trace_id,
            )
        data = get_stdcm_completed_data(r)
        if data is None or data.get("status") not in EXPECTED_VALID_STDCM_RESULTS:
            print(f"test FAILED: {None if data is None else data.get('status')}")
            raise STDCMException(
                error=data or "stream ended without a 'completed' event",
                status_code=r.status_code,
                trace_id=trace_id,
            )
        print(f"test PASSED: {data['status']}")
    except STDCMException as e:
        e.payload = stdcm_payload
        raise
    except Exception as e:  # noqa: BLE001
        raise STDCMException(error=str(e), payload=stdcm_payload, trace_id=trace_id)


def _make_stdcm_payload(
    op_list: list[str],
    rolling_stock: _RollingStock,
    timetable_range: TimetableTimeRange,
    towed_rs: list[int],
    forced_op_stops: list[Any],
) -> dict:
    """
    Generate a random stdcm payload
    """
    res = {
        "steps": _make_steps(op_list, timetable_range),
        "comfort": "STANDARD",
        "margin": "5%",
        "consist_schedule": {
            "boundaries": [],
            "values": [
                {
                    "rolling_stock_id": rolling_stock.id,
                    "total_length": max(
                        rolling_stock.length,
                        random.randint(400, 750),  # 400 to 750m
                    ),
                    "total_mass": max(
                        rolling_stock.mass,
                        random.randint(500_000, 2_500_000),  # 500 to 2500t
                    ),
                    "max_speed": min(
                        rolling_stock.max_speed,
                        random.randint(22, 38),  # 80 to 140 km/h
                    ),
                }
            ],
        },
        "forced_op_stops": forced_op_stops,
    }
    if towed_rs and random.randint(0, 5) > 0:
        res["towed_rolling_stock_id"] = random.choice(towed_rs)
    return res


def _make_steps(op_list: list[str], timetable_range: TimetableTimeRange) -> list[dict]:
    """
    Generate steps for the stdcm payloads
    """
    steps = []
    # Steps aren't sorted in any way, so long path are much more likely to fail
    n_steps = random.randint(2, 4)
    for _ in range(n_steps):
        steps.append(
            {
                "pathfinding_item": {
                    "location": {
                        "type": "operational_point_part_reference",
                        "operational_point": {
                            "type": "id",
                            "operational_point": _random_set_element(op_list),
                        },
                    },
                    "can_backtrack": False,
                }
            }
        )
    for i in range(1, n_steps - 1):
        if random.randint(0, 1) == 0:
            steps[i]["duration"] = random.randint(1, 30 * 60 * 1000)
            steps[i]["pathfinding_item"]["can_backtrack"] = True
    index_set_time = random.randint(-1, 0)  # first or last
    steps[index_set_time]["timing_data"] = {
        "arrival_time": timetable_range.make_random_time(),
        "arrival_time_tolerance_before": _to_ms(random.randint(0, 4 * 3_600)),
        "arrival_time_tolerance_after": _to_ms(random.randint(0, 4 * 3_600)),
    }
    steps[index_set_time]["duration"] = 1

    steps[-1]["duration"] = 1  # Force a stop at the end
    return steps


def _get_towed_rolling_stock_ids(session: Session, editoast_url: str) -> list[int]:
    r = session.get(f"{editoast_url}/towed_rolling_stock")
    r.raise_for_status()
    parsed = r.json()
    res = []
    for entry in parsed["results"]:
        res.append(entry["id"])
    return res


if __name__ == "__main__":
    session = conftest.session_no_fixture()
    infra_id = (
        int(_INFRA_ID)
        if _INFRA_ID is not None
        else get_infra(_EDITOAST_URL, _INFRA_NAME, session)
    )
    run(
        _EDITOAST_URL,
        towed_rs=None,
        scenario=Scenario(-1, -1, -1, infra_id, _TIMETABLE_ID, _TRAIN_SCHEDULE_SET_ID),
        session=session,
        n_test=_N_TESTS,
        log_folder=Path(__file__).parent / "errors",
        seed=int(_SEED) if _SEED is not None else None,
    )
