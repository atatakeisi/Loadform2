use serde_json::{json, Value};
fn base() -> Value {
    let mut j: Value = serde_json::from_str(include_str!("../fixtures/job.json")).unwrap();
    j["units"] = json!([{"id":"A","w":100,"d":150,"h":90,"g":100,"q":1,"stock":20,"rank":[1,1],"mode":["厳守","厳守"],"rot":[0],"handles":[],"evidence":""}]);
    j["truck"] = json!({"w":200,"d":300,"h":100,"door":200,"left":0,"high":100,"max":200,"blocks":[],"evidence":""});
    j["extra"] = json!(0);
    j["gap"] = json!(0);
    j
}
fn run(j: &Value) -> Value {
    serde_json::from_str(&slo::run(&j.to_string())).unwrap()
}
fn pair() -> Value {
    let mut j = base();
    let mut b = j["units"][0].clone();
    b["id"] = json!("B");
    j["units"].as_array_mut().unwrap().push(b);
    j["plan"] = json!({"boxes":[{"i":0,"r":0,"x":0,"y":0,"z":0},{"i":1,"r":0,"x":100,"y":150,"z":0}],"order":[[0,1],[0,1]]});
    j
}
fn has(j: &Value, code: &str) {
    let r = run(j);
    assert!(
        r["issues"].as_array().unwrap().iter().any(|v| v[0] == code),
        "{r}"
    )
}
#[test]
fn touch_wall() {
    let mut j = pair();
    assert_eq!(run(&j)["hard"], true);
    j["plan"]["boxes"][1]["x"] = json!(101);
    has(&j, "BOUNDS")
}
#[test]
fn overlap() {
    let mut j = pair();
    j["plan"]["boxes"][1]["y"] = json!(0);
    assert_eq!(run(&j)["hard"], true);
    j["plan"]["boxes"][1]["x"] = json!(99);
    has(&j, "OVERLAP")
}
#[test]
fn blocked() {
    let mut j = pair();
    j["plan"]["boxes"][1]["x"] = json!(0);
    j["units"][0]["rank"][1] = json!(2);
    has(&j, "BLOCKED");
    has(&j, "STRICT");
    j["plan"]["order"][1] = json!([1, 0]);
    assert_eq!(run(&j)["hard"], true);
    j["plan"]["order"][0] = json!([1, 0]);
    has(&j, "BLOCKED")
}
#[test]
fn rotation() {
    let mut j = base();
    j["units"][0]["w"] = json!(250);
    j["units"][0]["d"] = json!(50);
    assert_eq!(run(&j)["state"], "provably_infeasible");
    j["units"][0]["rot"] = json!([1]);
    assert_eq!(run(&j)["state"], "found")
}
#[test]
fn payload() {
    let mut j = pair();
    assert_eq!(run(&j)["mass"], 200);
    j["extra"] = json!(1);
    has(&j, "MASS");
    j["plan"] = Value::Null;
    assert_eq!(run(&j)["state"], "provably_infeasible")
}
#[test]
fn opening() {
    let mut j = pair();
    j["truck"]["high"] = json!(89);
    has(&j, "DOOR")
}
#[test]
fn obstacles() {
    let mut j = pair();
    j["truck"]["blocks"] = json!([[0, 160, 10, 10]]);
    has(&j, "PATH_COLUMN");
    j["truck"]["blocks"] = json!([[0, 20, 10, 10]]);
    has(&j, "COLUMN")
}
#[test]
fn cycle() {
    let mut j = pair();
    j["edges"][1] = json!([["A", "B"], ["B", "A"]]);
    assert!(run(&j)["error"].is_string())
}
#[test]
fn tamper() {
    let mut j = pair();
    j["plan"]["boxes"][1]["i"] = json!(0);
    has(&j, "ID");
    j = pair();
    j["plan"]["boxes"][1]["z"] = json!(1);
    has(&j, "FLOOR");
    j = pair();
    j["plan"]["order"][0] = json!([0, 0]);
    has(&j, "SEQUENCE");
    j = pair();
    j["plan"]["boxes"][0]["r"] = json!(3);
    has(&j, "ROT")
}
#[test]
fn missing() {
    let mut j = pair();
    j["units"][0]["q"] = json!(2);
    assert_eq!(run(&j)["missing"], json!([2]));
    j["units"][1]["id"] = json!("A");
    assert!(run(&j)["error"].is_string())
}
#[test]
fn unknown() {
    let mut j = pair();
    assert_eq!(run(&j)["checks"]["軸重・床荷重"], "UNKNOWN");
    j["entry"] = json!("側面");
    assert_eq!(run(&j)["checks"]["後方直線経路"], "UNSUPPORTED");
    j["units"][0]["g"] = Value::Null;
    assert!(run(&j)["error"].is_string())
}
#[test]
fn grip() {
    let mut j = pair();
    j["units"][0]["handles"] =
        json!([{"face":"B","p":[50,150,45],"radius":10,"reach":15,"phase":"両方"}]);
    j["units"][0]["rot"] = json!([1]);
    j["plan"]["boxes"][0]["r"] = json!(1);
    assert_eq!(run(&j)["warnings"][0][3], json!([-15, 40, 35, 0, 60, 55]))
}
#[test]
fn inventory() {
    let mut j = base();
    j["units"][0]["stock"] = json!(0);
    assert!(run(&j)["error"].is_string())
}
#[test]
fn opposing_orders() {
    let mut j = pair();
    j["plan"] = Value::Null;
    j["units"][1]["rank"] = json!([2, 2]);
    assert_eq!(run(&j)["state"], "found")
}
#[test]
fn gap() {
    let mut j = pair();
    j["gap"] = json!(1);
    has(&j, "DOOR");
    has(&j, "BLOCKED")
}

#[test]
fn priority_compacts_by_lane_before_loading_remaining_items() {
    let mut j = base();
    j["units"][0]["q"] = json!(3);
    j["truck"]["max"] = json!(300);
    j["priority"] = json!([
        {"i":1,"x":0,"y":220,"z":0,"r":0},
        {"i":2,"x":0,"y":90,"z":0,"r":0}
    ]);
    let r = run(&j);
    assert_eq!(r["state"], "found", "{r}");
    assert_eq!(r["plan"]["order"][0], json!([2, 1, 0]));
    assert_eq!(r["plan"]["boxes"][0]["y"], 0);
    assert_eq!(r["plan"]["boxes"][1]["y"], 150);
    assert_eq!(r["plan"]["boxes"][2]["x"], 100);
    j["truck"]["max"] = json!(150);
    assert!(run(&j)["error"].is_string());
}
#[test]
fn priority_respects_rotation_opening_and_obstacles() {
    let mut j = base();
    j["units"][0]["rot"] = json!([0, 1]);
    j["priority"] = json!([{"i":0,"x":90,"y":80,"z":0,"r":1}]);
    let r = run(&j);
    assert_eq!(
        r["plan"]["boxes"][0],
        json!({"i":0,"x":50,"y":0,"z":0,"r":1})
    );
    j["truck"]["blocks"] = json!([[70, 80, 30, 50]]);
    assert_eq!(
        run(&j)["plan"]["boxes"][0],
        json!({"i":0,"x":50,"y":130,"z":0,"r":1})
    );
    j["truck"]["blocks"] = json!([[70, 220, 30, 50]]);
    assert!(run(&j)["error"].is_string());
}

#[test]
fn wing_mirrors_depth_and_checks_both_operations() {
    let mut j = base();
    j["units"][0]["q"] = json!(2);
    j["truck"]["side"] = json!([["L", 20, 150, 100], ["R", 20, 150, 100]]);
    for (side, first_x) in [("左側", 100), ("右側", 0)] {
        j["entry"] = json!(side);
        let r = run(&j);
        assert_eq!(r["state"], "found", "{r}");
        assert_eq!(r["plan"]["boxes"][0]["x"], first_x);
        assert_eq!(r["plan"]["boxes"][0]["y"], 20);
        let far = &r["plan"]["boxes"][0]["i"];
        let near = &r["plan"]["boxes"][1]["i"];
        assert_eq!(r["plan"]["order"], json!([[far, near], [near, far]]));
        j["plan"] = r["plan"].clone();
        j["plan"]["order"] = json!([[near, far], [far, near]]);
        let bad = run(&j);
        for phase in 0..2 {
            assert!(bad["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|issue| issue[0] == "BLOCKED" && issue[3] == phase));
        }
        j["plan"]["boxes"][0]["y"] = json!(19);
        has(&j, "DOOR");
        j["plan"] = Value::Null;
    }
}
#[test]
fn wing_opening_limits_and_columns() {
    let mut j = base();
    j["entry"] = json!("左側");
    assert!(run(&j)["error"].is_string());
    j["truck"]["side"] = json!([["L", 0, 150, 89]]);
    assert_eq!(run(&j)["state"], "provably_infeasible");
    j["truck"]["side"] = json!([["L", 0, 150, 100]]);
    j["gap"] = json!(1);
    assert_eq!(run(&j)["state"], "provably_infeasible");
    j["gap"] = json!(0);
    j["plan"] = run(&j)["plan"].clone();
    j["truck"]["blocks"] = json!([[10, 10, 10, 10]]);
    has(&j, "PATH_COLUMN");
    j["plan"] = Value::Null;
    assert_eq!(run(&j)["plan"]["boxes"], json!([]));
    j["truck"]["blocks"] = json!([[185, 10, 15, 10]]);
    assert_eq!(run(&j)["plan"]["boxes"][0]["x"], 85);
}

#[test]
fn parked_spacing_in_all_directions() {
    for entry in ["後方", "左側", "右側"] {
        let mut j = base();
        j["units"][0]["q"] = json!(2);
        j["entry"] = json!(entry);
        j["spacing"] = json!(10);
        j["truck"]["w"] = json!(210);
        j["truck"]["d"] = json!(310);
        j["truck"]["door"] = json!(100);
        j["truck"]["side"] = json!([["L", 0, 150, 100], ["R", 0, 150, 100]]);
        let result = run(&j);
        assert_eq!(result["state"], "found", "{result}");
        j["plan"] = result["plan"].clone();
        j["spacing"] = json!(11);
        has(&j, "SPACING");
        j["plan"] = Value::Null;
        assert_eq!(run(&j)["plan"]["boxes"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn shared_side_clearance_uses_larger_value() {
    for (gap, spacing) in [(5, 10), (10, 5)] {
        let mut j = base();
        j["units"][0]["q"] = json!(2);
        j["gap"] = json!(gap);
        j["spacing"] = json!(spacing);
        j["truck"]["w"] = json!(210 + gap * 2);
        j["truck"]["door"] = j["truck"]["w"].clone();
        j["truck"]["d"] = json!(150);
        let r = run(&j);
        assert_eq!(r["state"], "found", "{r}");
    }
}

#[test]
fn door_once_and_extent_from_opposite_wall() {
    let mut j = base();
    j["plan"] = json!({"boxes":[{"i":0,"r":0,"x":30,"y":20,"z":0}],"order":[[0],[0]]});
    j["truck"]["side"] = json!([["L", 0, 300, 80], ["R", 0, 300, 80]]);
    j["truck"]["high"] = json!(80);
    for (entry, extent) in [("後方", 170), ("左側", 170), ("右側", 130)] {
        j["entry"] = json!(entry);
        let report = run(&j);
        assert_eq!(report["extent"], extent);
        assert_eq!(
            report["issues"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v[0] == "DOOR")
                .count(),
            1
        );
    }
}

#[test]
fn lean_clearance_vectors() {
    let cases = include_str!("../formal/cases.csv");
    assert_eq!(cases.lines().count(), 192);
    let mut j = pair();
    for line in cases.lines() {
        let fields: Vec<_> = line.split(',').collect();
        let num = |i: usize| json!(fields[i].parse::<i64>().unwrap());
        j["plan"]["boxes"][1]["x"] = num(0);
        j["plan"]["boxes"][1]["y"] = num(1);
        j["spacing"] = num(2);
        let report = slo::evaluate(&j).unwrap();
        assert_eq!(report, run(&j));
        let has = |code: &str| {
            report["issues"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v[0] == code)
        };
        assert_eq!(has("OVERLAP"), fields[3] == "OVERLAP", "{line}");
        assert_eq!(has("SPACING"), fields[3] == "SPACING", "{line}");
        assert_eq!(has("BOUNDS"), fields[4] == "true", "{line}");
    }
}

#[test]
fn rear_grip_respects_door_opening_frame() {
    let mut j = base();
    j["truck"] = json!({"w":2000,"d":3000,"h":2000,"door":1000,"left":500,"high":1000,"max":1000000,"blocks":[],"side":[],"evidence":"ok"});
    j["units"] = json!([{"id":"A","w":500,"d":500,"h":1000,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[{"face":"B","p":[250,500,960],"radius":80,"reach":200,"phase":"両方"}],"evidence":"ok"}]);
    j["plan"] = json!({"boxes":[{"i":0,"x":500,"y":2500,"z":0,"r":0}],"order":[[0],[0]]});
    let over_high = run(&j);
    assert_eq!(over_high["checks"]["取っ手空間"], "FAIL");
    assert_eq!(over_high["warnings"].as_array().unwrap().len(), 2);
    j["units"][0]["handles"][0]["p"] = json!([40, 500, 500]);
    assert_eq!(run(&j)["checks"]["取っ手空間"], "FAIL");
    j["units"][0]["handles"][0]["p"] = json!([250, 500, 500]);
    assert_eq!(run(&j)["checks"]["取っ手空間"], "PASS");
}

#[test]
fn transitive_order_cycle_avoided_during_search() {
    // When another valid lane exists, avoiding the transitive cycle A -> B -> C -> A finds a full plan.
    let mut j = base();
    j["truck"] = json!({"w":1500,"d":2000,"h":1000,"door":1500,"left":0,"high":1000,"max":100000,"blocks":[],"side":[],"evidence":""});
    j["units"] = json!([
        {"id":"D","w":500,"d":1500,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""},
        {"id":"A","w":500,"d":1000,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""},
        {"id":"B","w":1000,"d":450,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""},
        {"id":"C","w":500,"d":400,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""}
    ]);
    j["edges"] = json!([[["C", "A"]], []]);
    j["trial"] = json!(2);
    let r = run(&j);
    assert_eq!(r["report"]["hard"], true, "{r}");
    assert_eq!(r["state"], "found", "{r}");

    // When B blocks the entire truck width, C is skipped rather than creating a STRICT violation.
    let mut tight = base();
    tight["truck"] = json!({"w":1000,"d":2000,"h":1000,"door":1000,"left":0,"high":1000,"max":100000,"blocks":[],"side":[],"evidence":""});
    tight["units"] = json!([
        {"id":"A","w":500,"d":1000,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""},
        {"id":"B","w":1000,"d":450,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""},
        {"id":"C","w":500,"d":400,"h":500,"g":1000,"q":1,"stock":1,"rot":[0],"rank":[1,1],"mode":["自由","自由"],"handles":[],"evidence":""}
    ]);
    tight["edges"] = json!([[["C", "A"]], []]);
    tight["trial"] = json!(2);
    let rt = run(&tight);
    assert_eq!(rt["report"]["hard"], true, "{rt}");
    assert_eq!(rt["state"], "partial", "{rt}");
}

#[test]
fn duplicate_rot_and_tampered_duplicate_id() {
    let mut j = base();
    j["units"][0]["rot"] = json!([0, 0]);
    assert!(run(&j)["error"].is_string());
    let mut t = base();
    t["plan"] = json!({"boxes":[{"i":0,"r":3,"x":0,"y":0,"z":0},{"i":0,"r":0,"x":0,"y":0,"z":0}],"order":[[0],[0]]});
    let r = run(&t);
    assert_eq!(r["mass"], 100);
    assert!(r["issues"].as_array().unwrap().iter().any(|v| v[0] == "ROT"));
    assert!(r["issues"].as_array().unwrap().iter().any(|v| v[0] == "ID"));
}
