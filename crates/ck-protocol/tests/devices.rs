use ck_protocol::capability::{ALL, DEVICES};
use ck_protocol::{
    Device, DeviceReport, DeviceTrigger, Event, EventKind, Heartbeat, MAX_DEVICE_TEXT_LENGTH,
    MAX_DEVICES, MAX_DEVICES_EVENT_BYTES, devices_sha256,
};
use serde_json::{Value, json};

const OLD_HEARTBEAT: &str = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;

#[test]
fn device_heartbeat_round_trips_and_refuses_bad_hashes() {
    let mut json: Value = serde_json::from_str(OLD_HEARTBEAT).unwrap();
    assert!(ALL.contains(&DEVICES));
    assert_eq!(DEVICES, "devices");
    json["capabilities"] = json!([DEVICES]);
    json["devices_sha256"] = json!("ab".repeat(32));
    let heartbeat: Heartbeat = serde_json::from_value(json.clone()).unwrap();
    assert!(heartbeat.reports_within_limits());
    assert_eq!(serde_json::to_value(heartbeat).unwrap(), json);

    for bad in [
        "",
        "aa",
        &"ab".repeat(33),
        &"AB".repeat(32),
        &"xy".repeat(32),
    ] {
        json["devices_sha256"] = json!(bad);
        let heartbeat: Heartbeat = serde_json::from_value(json.clone()).unwrap();
        assert!(!heartbeat.reports_within_limits(), "{bad:?}");
    }
}

#[test]
fn devices_event_round_trips() {
    let json = json!({
        "stick_id": "03c9f556",
        "boot_id": "b",
        "seq": 1,
        "prev_hash": "",
        "sent_at": "2026-11-10T09:30:00Z",
        "kind": "devices",
        "payload": {
            "trigger": "selftest",
            "policy_in_force": true,
            "devices": [{
                "bus": "usb",
                "class": "hid",
                "vendor_product": "1234:abcd",
                "name": "Keyboard",
                "serial_sha256": "ab".repeat(32),
                "allowed": false,
                "blocked": true
            }]
        }
    });
    let event: Event = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(event.kind, EventKind::Devices);
    let report: DeviceReport = serde_json::from_value(event.payload.clone()).unwrap();
    assert_eq!(report.trigger, DeviceTrigger::SelfTest);
    assert!(report.is_valid());
    assert_eq!(serde_json::to_value(report).unwrap(), json["payload"]);
    assert_eq!(serde_json::to_value(event).unwrap(), json);
}

fn report() -> Value {
    json!({
        "trigger": "change",
        "policy_in_force": false,
        "devices": [{"bus": "pci", "class": "network", "allowed": true, "blocked": false}]
    })
}

#[test]
fn the_device_count_is_bounded_and_unknown_details_are_omitted() {
    let mut json = report();
    let device = json["devices"][0].clone();
    for count in [0, 128, 129] {
        json["devices"] = json!(vec![device.clone(); count]);
        let report: DeviceReport = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(report.is_valid(), count <= 128);
        assert_eq!(serde_json::to_value(report).unwrap(), json);
    }
}

#[test]
fn device_text_and_identifiers_are_bounded() {
    let mut json = report();
    let longest = "é".repeat(80);
    for field in ["bus", "class", "name"] {
        json["devices"][0][field] = json!(longest);
    }
    let report: DeviceReport = serde_json::from_value(json.clone()).unwrap();
    assert!(report.is_valid());

    for (field, bad_values) in [
        ("bus", ["", &"x".repeat(81), "usb\n", "usb\u{202e}"]),
        ("class", ["", &"x".repeat(81), "hid\n", "hid\u{202e}"]),
        ("name", ["", &"é".repeat(81), "name\n", "name\u{202e}"]),
        (
            "vendor_product",
            ["1234", "1234:xyz0", "123:abcd", "1234:abcde"],
        ),
        (
            "serial_sha256",
            ["serial-1234", "AA", &"AB".repeat(32), &"xy".repeat(32)],
        ),
    ] {
        for bad in bad_values {
            let mut json = json.clone();
            json["devices"][0][field] = json!(bad);
            let report: DeviceReport = serde_json::from_value(json).unwrap();
            assert!(!report.is_valid(), "{field}: {bad:?}");
        }
    }
}

#[test]
fn only_known_device_triggers_are_accepted() {
    let mut json = report();
    for trigger in ["boot", "change", "selftest"] {
        json["trigger"] = json!(trigger);
        let report: DeviceReport = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(report).unwrap(), json);
    }
    json["trigger"] = json!("command");
    assert!(serde_json::from_value::<DeviceReport>(json).is_err());
}

#[test]
fn the_inventory_hash_ignores_order_and_tracks_device_state() {
    let report: DeviceReport = serde_json::from_value(report()).unwrap();
    let mut devices = report.devices;
    let mut blocked = devices[0].clone();
    blocked.allowed = false;
    blocked.blocked = true;
    devices.push(blocked);

    let digest = devices_sha256(&devices);
    // SHA-256 of [{"bus":"pci","class":"network","allowed":false,"blocked":true},{"bus":"pci","class":"network","allowed":true,"blocked":false}].
    assert_eq!(
        digest,
        "e23fe693269ecd0668273d3e20a7d11f83b7c4fe9c4a62bc6113f9a0a54d9c27"
    );
    devices.reverse();
    assert_eq!(devices_sha256(&devices), digest);
    devices[0].blocked = false;
    assert_ne!(devices_sha256(&devices), digest);
    // The optional fields count only when present, so a report without them keeps its old digest.
    devices[0].blocked = true;
    devices[0].boot = Some(true);
    assert_ne!(devices_sha256(&devices), digest);
    devices[0].boot = None;
    devices[0].internal = Some(false);
    assert_ne!(devices_sha256(&devices), digest);
}

#[test]
fn a_maximal_report_fits_the_devices_event_bound() {
    let device = json!({
        "bus": "😀".repeat(MAX_DEVICE_TEXT_LENGTH), "class": "😀".repeat(MAX_DEVICE_TEXT_LENGTH), "name": "😀".repeat(MAX_DEVICE_TEXT_LENGTH),
        "vendor_product": "1234:abcd", "serial_sha256": "ab".repeat(32),
        "allowed": true, "blocked": true, "boot": false, "internal": false
    });
    let payload = json!({
        "trigger": "change", "policy_in_force": true,
        "devices": vec![device; MAX_DEVICES]
    });
    assert!(
        serde_json::from_value::<DeviceReport>(payload.clone())
            .unwrap()
            .is_valid()
    );
    let event: Event = serde_json::from_value(json!({
        "stick_id": "03c9f556", "boot_id": "b".repeat(64), "seq": u64::MAX,
        "prev_hash": "ab".repeat(32), "sent_at": "2026-11-10T09:30:00Z",
        "kind": "devices", "payload": payload
    }))
    .unwrap();
    assert!(event.canonical_bytes().len() < MAX_DEVICES_EVENT_BYTES);
}

#[test]
fn the_inventory_hash_covers_every_field_and_writes_utf8_unescaped() {
    let devices: Vec<Device> = serde_json::from_value(json!([
        {"bus": "usb", "class": "hid", "vendor_product": "1234:abcd", "name": "Clavier é",
         "serial_sha256": "ab".repeat(32), "allowed": false, "blocked": true},
        {"bus": "pci", "class": "network", "allowed": true, "blocked": false}
    ]))
    .unwrap();
    // Python: sha256(json.dumps(sorted_devices, separators=(",", ":"), ensure_ascii=False)).
    assert_eq!(
        devices_sha256(&devices),
        "b9567fe2f92b5776a5c6a7345c14cfe2d74a095d4568550ff85e35e2429183d4"
    );
}
