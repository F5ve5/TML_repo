use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    hash::Hash,
};
use ui_postproc::UiPayload;

use crate::{
    DEBUG,
    biner::EventFinal,
    debug,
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

    pub pid_to_uid: BTreeMap<u32, Vec<u32>>,
    pub timestamp_to_uid: BTreeMap<u64, Vec<u32>>,
    pub events_by_uid: Vec<EventFinal>,

    pub delta_map: BTreeMap<u64, i32>,
    pub delta_map_c: BTreeMap<u64, i32>,

    pub length_map: BTreeMap<u64, i32>,
    pub length_map_c: BTreeMap<u64, i32>,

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

        lup.initial_event_amount = iea;
        //The below line is only here instead of init because just putting "= 0" in init gives me an error for some reason
        *lup.length_map.entry(0).or_default() = 0;
        for e in snapshot.0 {
            update_lup(lup, e, true);
        }

        let lup = lup.ui_tx.as_ref().unwrap();

        lup.send(UiPayload::iea(iea)).expect("TX30 failed");
        lup.send(UiPayload::sst(snapshot.1)).expect("TX30 failed");
    });
}
#[inline]
pub fn process_etw(e: EventFinal) {
    if DEBUG {
        debug::update_post(&e.process_id);
    }

    with_lup(|lup| {
        if lup.lime_flagged {
            update_lup(lup, e, false);
        } else {
        }
    });
}

#[inline]
fn update_lup(lup0: &mut UiLoad, new_event: EventFinal, snapshot: bool) {
    let delta: i32;
    if new_event.opcode == Some(1) || snapshot {
        delta = 1;
    } else if new_event.opcode == Some(2) {
        delta = -1;
    } else {
        return;
    }
    if new_event.timestamp.is_none() {
        return;
    }

    let mut current_entry = round_filetime_to_nearest_second(&new_event.timestamp.unwrap());

    let mut current_entry = round_filetime_to_nearest_second(&new_event.timestamp.unwrap());
    *lup0.delta_map.entry(current_entry).or_default() += delta;
    *lup0.delta_map_c.entry(current_entry).or_default() += delta;

    //Update the length map as far in time as the delta map has progressed
    if let Some(last_event) = lup0.delta_map.last_key_value() {
        //Continue length map progression depending on behind value
        //There is always the default (iea) at the absolute beginning of the length map which is removed before merging to ui
        let x = lup0.length_map.range(..=current_entry).next_back();
        let mut prev_lm_v = x.unwrap().1.clone();

        while current_entry <= *last_event.0 {
            *lup0.length_map_c.entry(current_entry).or_insert(prev_lm_v) += delta;

            let entry = lup0.length_map.entry(current_entry).or_insert(prev_lm_v);
            *entry += delta;
            prev_lm_v = *entry;

            current_entry += 10_000_000;
        }
    }

    //See if the pid has already been registered in the pid to uid map
    if let Some(pid) = lup0
        .pid_to_uid
        .get_mut(&new_event.process_id.unwrap_or(u32::MAX))
    {
        //If yes, push a new uid into the vector paired with the pid
        pid.push(lup0.new_uid);
    } else {
        //If no, insert the new pid and the new uid along with it
        lup0.pid_to_uid
            .insert(new_event.process_id.unwrap_or(u32::MAX), vec![lup0.new_uid]);
    }

    //Also register it in the timestamp to uid map
    lup0.timestamp_to_uid
        .entry(current_entry)
        .or_default()
        .push(lup0.new_uid);

    //Lastly, push the new event into its'slot and prepare the next uid
    lup0.events_by_uid.push(new_event);
    lup0.new_uid += 1;
}

pub fn get_backend_payload(upo: ui_postproc::UPOpcode) {
    let up = match upo.xI {
        3 => ui_postproc::UiPayload::delta_map(with_lup(|lup| lup.delta_map.clone())),
        4 => ui_postproc::UiPayload::length_map(with_lup(|lup| {
            let mut lm_clone = lup.length_map.clone();
            //If not already apparent, the thing with popping the first entry of the lengthmap every time before sending is
            //because there is a stray 0 at the start of the lengthmap to make it so that events that appear at the start
            //of the graph (that looks for the value of the key value before it) always have a kv to refer to;
            //So if an event appears at the start that says that the process count decreased by 1 at that point then it'll
            //know that it should now be -1 without extra exception logic
            lm_clone.pop_first();
            return lm_clone;
        })),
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
        delta_map_c: lup.delta_map_c.clone(),
        length_map_c: lup.length_map_c.clone(),
        events_by_uid: lup.events_by_uid.clone(),
        ..Default::default()
    });
    with_lup(|lup| {
        lup.delta_map_c.clear();
        lup.length_map_c.clear();
        lup.events_by_uid.clear();
    });

    with_rup(|rup| {
        rup.delta_map_c.extend(lup_mini_clone.delta_map_c);
        rup.length_map_c.extend(lup_mini_clone.length_map_c);
        rup.events_by_uid.extend(lup_mini_clone.events_by_uid);
    });
}
