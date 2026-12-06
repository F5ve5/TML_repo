use crate::biner::EventFinal;

use std::sync::{OnceLock,Mutex};

pub static PRE_UI: Mutex<Vec<Option<u32>>> = Mutex::new(Vec::new());
pub static POST_UI: Mutex<Vec<Option<u32>>> = Mutex::new(Vec::new());

pub fn update_pre(pid:&Option<u32>){
    PRE_UI.lock().unwrap().push(pid.clone());
}

pub fn update_post(pid:&Option<u32>){
    POST_UI.lock().unwrap().push(pid.clone());
}

pub fn compare(){
    let mut matched_pids: Vec<Option<u32>> = Vec::new();
    let mut nonmatch_count = 0;

    let pre_events = PRE_UI.lock().unwrap();

    for e in POST_UI.lock().unwrap().iter().enumerate(){
        if pre_events[e.0] == *e.1{
            matched_pids.push(*e.1)
        }else{
            nonmatch_count += 1;
        }
    }

    println!();
    println!("A==========A");
    println!("Matches: {}", matched_pids.len());
    println!("Non-matches: {}", nonmatch_count);
    println!("V==========V");
}