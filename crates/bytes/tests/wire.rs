use serde::{Deserialize, Serialize};
#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Event {
    Ready,
    Number(u64),
    Pair(String, i32),
    Packet {
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
}

// Reference bytes captured from aingle_middleware_bytes 0.0.3.
fn round_trip<T: Serialize + std::fmt::Debug + PartialEq + serde::de::DeserializeOwned>(
    v: &T,
    expected: &[u8],
) {
    assert_eq!(aingle_middleware_bytes::encode(v).unwrap(), expected);
    let restored: T = aingle_middleware_bytes::decode(expected).unwrap();
    assert_eq!(&restored, v);
}

#[test]
fn legacy_messagepack_records() {
    let events = vec![
        Event::Ready,
        Event::Number(u64::MAX),
        Event::Pair("Córtex".into(), -2147),
        Event::Packet {
            data: vec![0, 1, 255, 128],
        },
    ];
    round_trip(&events[0], &[129, 165, 82, 101, 97, 100, 121, 192]);
    round_trip(
        &events[1],
        &[
            129, 166, 78, 117, 109, 98, 101, 114, 207, 255, 255, 255, 255, 255, 255, 255, 255,
        ],
    );
    round_trip(
        &events[2],
        &[
            129, 164, 80, 97, 105, 114, 146, 167, 67, 195, 179, 114, 116, 101, 120, 209, 247, 157,
        ],
    );
    round_trip(
        &events[3],
        &[
            129, 166, 80, 97, 99, 107, 101, 116, 129, 164, 100, 97, 116, 97, 196, 4, 0, 1, 255, 128,
        ],
    );

    let mut list = vec![0x94];
    for event in &events {
        list.extend(aingle_middleware_bytes::encode(event).unwrap());
    }
    round_trip(&events, &list);
    round_trip(&Some(events), &list);
    round_trip(&(), &[0xc0]);
}
