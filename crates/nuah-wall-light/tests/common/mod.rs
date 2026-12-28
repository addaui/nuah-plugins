// SPDX-License-Identifier: Apache-2.0
//! Speaks to *hand* over its socket, as the plugin will.
#![allow(dead_code)]
use nuah_wall_light::orders::*;
use serde::de::DeserializeOwned;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_nuah-hand");
pub type Said<T> = Result<T, Problem>;
pub type Files = Vec<(String, Vec<u8>)>;

pub struct Talk {
    to: UnixStream,
    from: BufReader<UnixStream>,
}
impl Talk {
    pub fn to(socket: &Path) -> Talk {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            match UnixStream::connect(socket) {
                Ok(to) => {
                    let from = BufReader::new(to.try_clone().unwrap());
                    return Talk { to, from };
                }
                Err(e) if Instant::now() > until => panic!("{e}"),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }
    pub fn raw(&mut self, line: &str) -> String {
        writeln!(self.to, "{line}").unwrap();
        let mut answer = String::new();
        self.from.read_line(&mut answer).unwrap();
        answer
    }
    pub fn ask<T: DeserializeOwned>(&mut self, order: &Order, files: &[&[u8]]) -> Said<T> {
        let mut line = serde_json::to_vec(order).unwrap();
        line.push(b'\n');
        files.iter().for_each(|f| line.extend_from_slice(f));
        self.to.write_all(&line).unwrap();
        let mut answer = String::new();
        self.from.read_line(&mut answer).unwrap();
        match serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{e}: {answer}")) {
            Answer::Done(d) => Ok(d),
            Answer::Problem(p) => Err(p),
        }
    }
    pub fn start(&mut self, s: Start, files: &[&[u8]]) -> Said<State> {
        self.ask(&Order::Start(s), files)
    }
    /// All it printed, once it has ended.
    pub fn end(&mut self, room: &str) -> State {
        let (mut from, mut log) = (0, String::new());
        loop {
            let order = Order::Follow {
                room: room.into(),
                from,
                wait_ms: 20_000,
            };
            let s: State = self.ask(&order, &[]).unwrap();
            log += &s.log;
            from = s.next;
            if s.ended.is_some() {
                return State { log, ..s };
            }
        }
    }
    pub fn collect(&mut self, room: &str) -> Said<(Files, Vec<Refused>)> {
        let c: Collected = self.ask(&Order::Collect { room: room.into() }, &[])?;
        let files = c.files.into_iter().map(|f| {
            let mut b = vec![0; f.size as usize];
            self.from.read_exact(&mut b).unwrap();
            (f.name, b)
        });
        Ok((files.collect(), c.refused))
    }
    pub fn remove(&mut self, room: &str) -> Said<()> {
        self.ask(&Order::Remove { room: room.into() }, &[])
    }
    pub fn rooms(&mut self) -> Vec<RoomLine> {
        self.ask::<Rooms>(&Order::Rooms, &[]).unwrap().rooms
    }
}

pub fn python(room: &str, code: &str) -> Start {
    Start {
        room: room.into(),
        command: ["python3", "-Ic", code].map(String::from).to_vec(),
        files: vec![],
        env: vec![],
        packages: None,
        way_out: None,
        limits: Limits {
            cores: 1.0,
            memory_mb: 256,
            ms: 20_000,
            disk_mb: 50,
            processes: 32,
        },
        results: vec![],
    }
}
pub fn shows() -> Vec<PathBuf> {
    ["/usr", "/lib", "/lib64", "/bin", "/etc"]
        .map(PathBuf::from)
        .to_vec()
}
pub fn folders(rooms: &Path) -> usize {
    std::fs::read_dir(rooms).unwrap().count()
}
