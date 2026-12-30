use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    hash::Hash,
};
use ui_postproc::UiPayload;

use crate::{
    DEBUG,
    biner::EventFinal,
    debug, misc,
    misc::round_filetime_to_nearest_second,
    ui_postproc::{self, UiPayload::length_map, with_rup},
    ui_preproc,
};

#[derive(Default, Debug, Clone)]
pub struct UiLoad {
    //Option<> just so I can default the struct
    pub ui_tx: Option<std::sync::mpsc::Sender<UiPayload>>,

    pub lime_flagged: bool,

    pub snapshot_time: u64,
    pub initial_event_amount: i32,

    pub pid_to_uid: HashMap<u32, Vec<u32>>,
    pub timestamp_to_uid: BTreeMap<u64, Vec<u32>>,
    pub events_by_uid: Vec<EventFinal>,

    pub delta_map: Vec<i32>,
    pub delta_map_c: (u64, Vec<i32>),

    pub length_map: Vec<i32>,
    pub length_map_c: Vec<i32>,

    //lup specific
    pub new_uid: u32,
}

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub struct PidPlusOpcode {
    pid: Option<u32>,
    opcode: Option<u8>,
}

thread_local! {
    static LOCAL_UI_PAYLOAD: RefCell<UiLoad> = RefCell::new(UiLoad::default());
}
#[inline]
fn with_lup<R>(f: impl FnOnce(&mut UiLoad) -> R) -> R {
    LOCAL_UI_PAYLOAD.with(|cell| {
        let mut lup = cell.borrow_mut();
        f(&mut *lup)
    })
}

pub fn init_globals(ui_tx: std::sync::mpsc::Sender<ui_postproc::UiPayload>) {
    LOCAL_UI_PAYLOAD.with(|cell| {
        let mut lup = cell.borrow_mut();
        *lup = UiLoad::default();
        lup.initial_event_amount = -1;
        lup.ui_tx = Some(ui_tx);
        lup.lime_flagged = false;
        lup.new_uid = 0;
    });
}

pub fn process_snapshot(snapshot: (Vec<EventFinal>, u64)) {
    with_lup(|lup| {
        let iea = snapshot.0.len() as i32;
        lup.length_map.push(iea);

        let sst = snapshot.1;
        lup.snapshot_time = sst;

        let lup_tx = lup.ui_tx.as_ref().unwrap();
        lup_tx.send(UiPayload::iea(iea)).expect("TX30 failed");
        lup_tx.send(UiPayload::sst(sst)).expect("TX30 failed");
    });
}
#[inline]
pub fn process_etw(e: EventFinal) {
    if DEBUG {
        debug::update_post(&e.process_id);
    }

    with_lup(|lup| {
        if e.timestamp.is_some() {
            match e.opcode {
                Some(1) => update_lup(lup, e.timestamp.unwrap(), 1),
                Some(2) => update_lup(lup, e.timestamp.unwrap(), -1),
                _ => {}
            };
        }
    });
}

#[inline]
fn update_lup(lup0: &mut UiLoad, events: &[(i32, u64)]) {
    for e in events.iter().enumerate() {
        let i = e.0;
        let delta = e.1.0;
        let raw_timestamp = e.1.1;

        let mut rounded_timestamp = round_filetime_to_nearest_second(raw_timestamp);

        let current_c_timeline_start = lup0.delta_map_c.0;

        let current_c_entry_index =
            misc::round_filetime_to_nearest_second(rounded_timestamp - current_c_timeline_start);

        let current_c_timeline_length = lup0.delta_map_c.1.len() as u64;

        if current_c_timeline_length <= current_c_entry_index {
            let ex_len = current_c_entry_index - current_c_timeline_length;
            lup0.delta_map_c.1.extend(vec![0i32; ex_len as usize])
        }
    }
}

fn register_to_uid(lup0: &mut UiLoad, new_event: EventFinal) {
    lup0.pid_to_uid
        .entry(new_event.process_id.unwrap_or(u32::MAX))
        .or_default()
        .push(lup0.new_uid);

    lup0.events_by_uid.push(new_event);
    lup0.new_uid += 1;
}

pub fn get_backend_payload(upo: ui_postproc::UPOpcode) {
    let up = match upo.xI {
        3 => ui_postproc::UiPayload::null(()),
        4 => ui_postproc::UiPayload::null(()),
        _ => ui_postproc::UiPayload::null(()),
    };
    with_lup(|lup| {
        lup.ui_tx
            .as_ref()
            .unwrap()
            .send(up)
            .expect("Preprocessing TX failed");
    });
}

pub fn mini_merge() {
    //The mini-merge is only ran after an etw event batch read, thus confirming etw activity upon first run
    with_lup(|lup| {
        if !lup.lime_flagged && !lup.length_map_c.is_empty() {
            lup.ui_tx
                .as_ref()
                .unwrap()
                .send(ui_postproc::UiPayload::length_map_c(
                    lup.length_map_c.clone(),
                ))
                .expect("Preprocessing TX failed");
            lup.length_map_c.clear();
            lup.lime_flagged = true;
        }
    });

    //The actual mini-merge logic
    let lup_mini_clone = with_lup(|lup| UiLoad {
        delta_map_c: std::mem::take(&mut lup.delta_map_c),
        length_map_c: std::mem::take(&mut lup.length_map_c),
        events_by_uid: std::mem::take(&mut lup.events_by_uid),
        timestamp_to_uid: std::mem::take(&mut lup.timestamp_to_uid),
        pid_to_uid: std::mem::take(&mut lup.pid_to_uid),
        ..Default::default()
    });

    with_rup(|rup| {
        rup.length_map_c.extend(lup_mini_clone.length_map_c);

        rup.events_by_uid.extend(lup_mini_clone.events_by_uid);

        for (t, u) in lup_mini_clone.timestamp_to_uid {
            rup.timestamp_to_uid.entry(t).or_default().extend(u);
        }
    });
}
