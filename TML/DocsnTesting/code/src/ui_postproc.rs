use windows::Win32::Graphics::Dxgi::DXGI_OUTDUPL_POINTER_SHAPE_TYPE;

use crate::{biner::EventFinal, misc::round_filetime_to_nearest_second, ui_preproc::UiLoad};

use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
};

pub static READY_UI_PAYLOAD: OnceLock<Mutex<UiLoad>> = OnceLock::new();
pub fn with_rup<R>(f: impl FnOnce(&mut UiLoad) -> R) -> R {
    let mutex = READY_UI_PAYLOAD.get().unwrap();
    let mut guard = mutex.lock().unwrap();
    f(&mut *guard)
}

pub fn init_globals(ui_tx: std::sync::mpsc::Sender<UiPayload>) {
    READY_UI_PAYLOAD
        .set(Mutex::new(UiLoad::default()))
        .expect("READY_UI_PAYLOAD already initialized");

    with_rup(|rup| rup.ui_tx = Some(ui_tx))
}

pub fn handle_payload(opcode: UPOpcode, preproc_tx: &std::sync::mpsc::Sender<UPOpcode>) {
    with_rup(|rup| {
        let up = match opcode.xI {
            2 => UiPayload::loading(2),
            3 => {
                preproc_tx.send(opcode).expect("Postprocessing TX failed");
                UiPayload::loading(3)
            }
            4 => {
                preproc_tx.send(opcode).expect("Postprocessing TX failed");
                UiPayload::loading(4)
            }
            5 => {
                let dmc = rup.delta_map_c.clone();
                rup.delta_map_c.clear();
                UiPayload::delta_map_c(dmc)
            }
            6 => {
                let lmc = rup.length_map_c.clone();
                rup.length_map_c.clear();
                UiPayload::length_map_c(lmc)
            }
            8 => {
                let uids_at_time: Vec<u32> = rup
                    .timestamp_to_uid
                    .range(opcode.xII - 1..=opcode.xII + 1)
                    .flat_map(|(_, v)| v.iter().copied())
                    .collect();

                let mut events_at_time: Vec<EventFinal> = Vec::new();

                for uid in uids_at_time {
                    events_at_time.push(rup.events_by_uid[uid as usize].clone());
                }

                println!("{}", rup.events_by_uid.len());
                let mut count = 0;
                for kv in rup.timestamp_to_uid.iter() {
                    count += kv.1.len();
                }
                println!("{}", count);
                println!();

                UiPayload::events_at_time((opcode.xII, events_at_time))
            }
            _ => UiPayload::null(()),
        };
        rup.ui_tx
            .as_ref()
            .unwrap()
            .send(up)
            .expect("Postprocessing TX failed");
    });
}

#[derive(Default, Clone, Debug)]
pub struct UPOpcode {
    pub xI: u8,
    pub xII: u64,
    pub xIII: u64,
}
#[derive(Clone, Debug)]
#[repr(u8)]
pub enum UiPayload {
    loading(u8) = 0,
    iea(i32) = 1,
    events(Vec<EventFinal>) = 2,
    delta_map(BTreeMap<u64, i32>) = 3,
    length_map(BTreeMap<u64, i32>) = 4,
    delta_map_c(BTreeMap<u64, i32>) = 5,
    length_map_c(BTreeMap<u64, i32>) = 6,
    sst(u64) = 7,
    events_at_time((u64, Vec<EventFinal>)) = 8,
    events_at_pid((u32, Vec<EventFinal>)) = 9,
    null(()) = 255,
}
//As you can't actually cast the enum variant as u8 which makes the whole #[repr(u8)] completely useless(?)
impl UiPayload {
    pub fn tag(&self) -> u8 {
        match self {
            Self::loading(_) => 0,
            Self::iea(_) => 1,
            Self::events(_) => 2,
            Self::delta_map(_) => 3,
            Self::length_map(_) => 4,
            Self::delta_map_c(_) => 5,
            Self::length_map_c(_) => 6,
            Self::sst(_) => 7,
            Self::events_at_time(_) => 8,
            Self::events_at_pid(_) => 9,
            Self::null(_) => 255,
        }
    }
}
//How the ui-payload-opcode works is that an initialized version of it is sent from the UI thread to this thread whose only purpose is to give information to said UI thread. The following is an explanation of how the merge-opcode works:
//
//The load_type is a u8 that indicates what type of data is being sent. The following indicators determine what scope of that data is sent, what I have in mind right now is that indicator0 determines the starting point of the data-
//interval and indicator1 the end point of the data-interval, what indicator 2 is to determine I'm not too sure of yet but it'll probably have something to do with the verbosity or type of data being sent. This is the starting-
//arithmetic or whatever, below I elaborate furhter on the developing specifics.
//
//load_type
//1 = delta_map
//2 = initial_event_amount
//For the first load-type, the three indicators do nothing and the entire BTreeMap is sent over by the TX
