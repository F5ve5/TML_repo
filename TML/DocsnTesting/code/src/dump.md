        egui::CentralPanel::default().show(ctx, |ui| {
            if self.green_flag && self.lime_flag {
                egui_plot::Plot::new("length_graph")
                    .height(self.initial_event_amount as f32 + 300f32)
                    .grid_color(Color32::DARK_BLUE)
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(BarChart::new("my bc", self.bars.clone()));

                        if plot_ui.response().clicked() {
                            if let Some(pointer) = plot_ui.pointer_coordinate() {
                                self.current_requests.push(UPOpcode {
                                    xI: 2,
                                    xII: pointer.x as u64 * 10_000_000 + self.first,
                                    xIII: 0,
                                })
                            }
                        }
                    });
            }
        });

        




                let mut pid_v: Vec<u32> = vec![];
                for v in rup.events_by_uid.iter(){
                    let mut closest_start: u64 = 0;                
                    for e in v.iter().enumerate(){
                        let t = e.1.timestamp.unwrap();
                        let o = e.1.opcode.unwrap();
                        if o == 1{
                            if t > closest_start && t <= opcode.xII{
                                closest_start = t;
                            }
                        }
                    }
                    for e in v{
                        let t = e.timestamp.unwrap();
                        let o = e.opcode.unwrap();
                        if o == 2{
                            if t >= closest_start{
                                if t < opcode.xII{
                                    continue;
                                }else{
                                    pid_v.push(e.process_id.unwrap_or(0));
                                }
                            }
                        }
                    }
                }

                



                                let mut pid_v: Vec<u32> = vec![];
                for events in rup.events_by_uid.iter() {
                    let latest_start = events
                        .iter()
                        .filter_map(|e| {
                            let t = e.timestamp?;
                            let o = e.opcode?;
                            if o == 1 && t <= opcode.xII {
                                Some(t)
                            } else {
                                None
                            }
                        })
                        .max();

                    let Some(start) = latest_start else {
                        continue;
                    };

                    let terminated = events.iter().any(|e| {
                        matches!(
                            (e.timestamp, e.opcode),
                            (Some(t), Some(2)) if t >= start && t < opcode.xII
                        )
                    });

                    if !terminated {
                        if let Some(pid) = events.first().and_then(|e| e.process_id) {
                            pid_v.push(pid);
                        }
                    }
                }

                for pid in pid_v {
                    print!("{:?} ", pid);
                }
                UiPayload::loading(2)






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


    
                println!(
                    "yabadas: {}",
                    if events_at_time.len() >= 1 {
                        events_at_time[0].process_id.unwrap_or(69)
                    } else {
                        420
                    }
                );