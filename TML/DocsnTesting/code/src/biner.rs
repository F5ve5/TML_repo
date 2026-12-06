use crate::{DEBUG, cypher, misc, pref::{WANTED_EVENT_HEADER_INFO, WANTED_PROPS}, debug};

use windows::Win32::System::Diagnostics::Etw::*;
use std::{mem::size_of_val};

#[inline]
pub fn unbin_events(bin_vec: &[u8]) -> Vec<EventFinal>{

    let mut ef_vec: Vec<EventFinal> = Vec::new();

    let mut current_byte: usize = 0;

    let mut header_value_amount: u8;
    let mut event_bytelen: u32;

    let mut header_value_index: u8;
    let mut header_value_size: u32;
    let mut header_value: &[u8];

    let mut property_name_index: u8;
    let mut property_value_type: u8;
    let mut property_valuebuffer_size: u32;
    let mut property_value_buffer: &[u8];

    while current_byte < bin_vec.len(){
        let mut ehvf_vec: Vec<EventHeaderValueFinal> = Vec::new();
        let mut epf_vec: Vec<EventPropertyFinal> = Vec::new();

        let mut ef = EventFinal::default();

        current_byte += 1;

        event_bytelen = u32::from_le_bytes([bin_vec[1], bin_vec[2], bin_vec[3], bin_vec[4]]);
            current_byte += 4;

        header_value_amount = bin_vec[current_byte];
            current_byte += 1;

        while header_value_amount > 0{
            header_value_amount -= 1; 

            header_value_index = bin_vec[current_byte];
                current_byte += 1;
            header_value_size = u32::from_le_bytes([bin_vec[current_byte], bin_vec[current_byte + 1], bin_vec[current_byte + 2], bin_vec[current_byte + 3]]);
                current_byte += 4;
            header_value = &bin_vec[current_byte..(current_byte + header_value_size as usize)];
                current_byte += header_value_size as usize;

            if header_value_index == 5{
                ef.process_id = Some(u32::from_le_bytes([
                header_value[0], 
                header_value[1], 
                header_value[2], 
                header_value[3],
                ]));
                continue;
            }
            if header_value_index == 6 {
                ef.timestamp = Some(u64::from_le_bytes([
                header_value[0], 
                header_value[1], 
                header_value[2], 
                header_value[3], 
                header_value[4], 
                header_value[5], 
                header_value[6], 
                header_value[7]
                ]));
                continue;
            }
            if header_value_index == 12 {
                ef.opcode = Some(header_value[0]);
                continue;
            }
            
            ehvf_vec.push(EventHeaderValueFinal{
                index: header_value_index,
                value: header_value.to_vec()
            });
        }
        ef.other_header_values = Some(ehvf_vec);

        while (current_byte as u32) < event_bytelen{
            property_name_index = bin_vec[current_byte];
                current_byte += 1;
            property_value_type = bin_vec[current_byte];
                current_byte += 1;
            property_valuebuffer_size = u32::from_le_bytes([bin_vec[current_byte], bin_vec[current_byte + 1], bin_vec[current_byte + 2], bin_vec[current_byte + 3]]);
                current_byte += 4;
            property_value_buffer = &bin_vec[current_byte..(current_byte + property_valuebuffer_size as usize)];
                current_byte += property_valuebuffer_size as usize;

            epf_vec.push(EventPropertyFinal{
                name_index: property_name_index,
                type_index: property_value_type,
                value: property_value_buffer.to_vec()
            });
        }
        ef.properties = Some(epf_vec);

        ef_vec.push(ef);
    }

    ef_vec
}
#[inline]
pub fn unbin_one_event(bin_vec: &[u8]) -> Option<EventFinal> {
    let mut current_byte: usize = 0;

    if bin_vec.len() < 6 {
        return None;
    }

    // Skip the first byte (your original code did this)
    current_byte += 1;

    // Read event byte length
    let event_bytelen = u32::from_le_bytes([
        bin_vec[current_byte],
        bin_vec[current_byte + 1],
        bin_vec[current_byte + 2],
        bin_vec[current_byte + 3],
    ]);
    current_byte += 4;

    // Prepare output
    let mut ef = EventFinal::default();
    let mut ehvf_vec: Vec<EventHeaderValueFinal> = Vec::new();
    let mut epf_vec: Vec<EventPropertyFinal> = Vec::new();

    // Header values
    let mut header_value_amount = bin_vec[current_byte];
    current_byte += 1;

    while header_value_amount > 0 {
        header_value_amount -= 1;

        let header_value_index = bin_vec[current_byte];
        current_byte += 1;

        let header_value_size = u32::from_le_bytes([
            bin_vec[current_byte],
            bin_vec[current_byte + 1],
            bin_vec[current_byte + 2],
            bin_vec[current_byte + 3],
        ]);
        current_byte += 4;

        let header_value = &bin_vec[current_byte..current_byte + header_value_size as usize];
        current_byte += header_value_size as usize;

        match header_value_index {
            5 => {
                ef.process_id = Some(u32::from_le_bytes([
                    header_value[0],
                    header_value[1],
                    header_value[2],
                    header_value[3],
                ]));
            }
            6 => {
                ef.timestamp = Some(u64::from_le_bytes([
                    header_value[0],
                    header_value[1],
                    header_value[2],
                    header_value[3],
                    header_value[4],
                    header_value[5],
                    header_value[6],
                    header_value[7],
                ]));
            }
            12 => {
                ef.opcode = Some(header_value[0]);
            }
            _ => {
                ehvf_vec.push(EventHeaderValueFinal {
                    index: header_value_index,
                    value: header_value.to_vec(),
                });
            }
        }
    }

    ef.other_header_values = Some(ehvf_vec);

    // Properties
    while (current_byte as u32) < event_bytelen {
        let property_name_index = bin_vec[current_byte];
        current_byte += 1;

        let property_value_type = bin_vec[current_byte];
        current_byte += 1;

        let property_value_buffer_size = u32::from_le_bytes([
            bin_vec[current_byte],
            bin_vec[current_byte + 1],
            bin_vec[current_byte + 2],
            bin_vec[current_byte + 3],
        ]);
        current_byte += 4;

        let property_value_buffer =
            &bin_vec[current_byte..current_byte + property_value_buffer_size as usize];
        current_byte += property_value_buffer_size as usize;

        epf_vec.push(EventPropertyFinal {
            name_index: property_name_index,
            type_index: property_value_type,
            value: property_value_buffer.to_vec(),
        });
    }

    ef.properties = Some(epf_vec);

    Some(ef)
}

#[derive(Debug)]
#[derive(Clone)]
pub struct EventHeaderValueFinal{
    pub index: u8,
    pub value: Vec<u8>,
}
#[derive(Debug)]
#[derive(Clone)]
pub struct EventPropertyFinal{
    pub name_index: u8,
    pub type_index: u8,
    pub value: Vec<u8>
}
#[derive(Debug, Default, Clone)]
pub struct EventFinal{
    pub other_header_values: Option<Vec<EventHeaderValueFinal>>,
    pub timestamp: Option<u64>,
    pub opcode: Option<u8>,
    pub process_id: Option<u32>,
    
    pub properties: Option<Vec<EventPropertyFinal>>,
}

#[inline]
pub fn bin_event_property(name_index_b: u8, type_index_b: u8, property_buffer_b: &[u8]) -> Vec<u8>{

    let mut bin_vec: Vec<u8> = Vec::new();
    let p_buf_size_b = (property_buffer_b.len() as u32).to_le_bytes();
    
    bin_vec.push(name_index_b);
    bin_vec.push(type_index_b);
    bin_vec.extend_from_slice(&p_buf_size_b);
    bin_vec.extend_from_slice(property_buffer_b);

    bin_vec
}

#[inline]
pub fn bin_event_header(event_header: &EVENT_HEADER) -> Vec<u8>{
    
let mut bin_vec: Vec<u8> = Vec::new();

let header_value_amount_b: u8 = WANTED_EVENT_HEADER_INFO.iter().filter(|&&x| x).count() as u8;

bin_vec.push(header_value_amount_b);
    
if WANTED_EVENT_HEADER_INFO[0] {
    let data_b = event_header.Size.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(0u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[1] {
    let data_b = event_header.HeaderType.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(1u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[2] {
    let data_b = event_header.Flags.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(2u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[3] {
    let data_b = event_header.EventProperty.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(3u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[4] {
    let data_b = event_header.ThreadId.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(4u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[5] {
    let data_b = event_header.ProcessId.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(5u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);

    if DEBUG{
        debug::update_pre(&Some(event_header.ProcessId));
    }
}

if WANTED_EVENT_HEADER_INFO[6] {
    let data_b = event_header.TimeStamp.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(6u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[7] {
    let data_b = event_header.ProviderId.to_u128().to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(7u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[8] {
    let data_b = event_header.EventDescriptor.Id.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(8u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[9] {
    let data_b = event_header.EventDescriptor.Version.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(9u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[10] {
    let data_b = event_header.EventDescriptor.Channel.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(10u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[11] {
    let data_b = event_header.EventDescriptor.Level.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(11u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[12] {
    let data_b = event_header.EventDescriptor.Opcode.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(12u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[13] {
    let data_b = event_header.EventDescriptor.Task.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(13u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[14] {
    let data_b = event_header.EventDescriptor.Keyword.to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(14u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[15] {
    let data_b = event_header.ActivityId.to_u128().to_le_bytes();
    let data_size = size_of_val(&data_b) as u32;
    let data_size_b = data_size.to_le_bytes();

    bin_vec.push(15u8);
    bin_vec.extend_from_slice(&data_size_b);
    bin_vec.extend_from_slice(&data_b);
}

if WANTED_EVENT_HEADER_INFO[16] {
    bin_vec.push(16u8);

    unsafe {
        if (event_header.Flags as u32) & EVENT_HEADER_FLAG_PRIVATE_SESSION != 0 {
            let data_b = event_header.Anonymous.ProcessorTime.to_le_bytes();
            let data_size = size_of_val(&data_b) as u32;
            let data_size_b = data_size.to_le_bytes();

            bin_vec.extend_from_slice(&data_size_b);
            bin_vec.extend_from_slice(&data_b);
        } else {
            let data_b0 = event_header.Anonymous.Anonymous.KernelTime.to_le_bytes();
            let data_b1 = event_header.Anonymous.Anonymous.UserTime.to_le_bytes();

            let data_size = (
                size_of_val(&data_b0) +
                size_of_val(&data_b1)
            ) as u32;

            let data_size_b = data_size.to_le_bytes();

            bin_vec.extend_from_slice(&data_size_b);
            bin_vec.extend_from_slice(&data_b0);
            bin_vec.extend_from_slice(&data_b1);
        }
    }
}       

    bin_vec
}