use std::time::{Instant, Duration};
use std::collections::HashMap;

#[derive(Debug, Hash, PartialEq, Eq)]
pub enum PerfMeterValue {
    IngestionWritingSymbols,
    IngestionWritingEdges,
    IngestionReadingOne,
    DigestionToDatabase,
    DatabaseReadingOne,
}



struct Timer {
    start: Instant,
    end: Instant,
    elapsed: Duration
}


impl Timer {
    fn new() -> Self {
        Timer {
            start: Instant::now(),
            end: Instant::now(),
            elapsed: Duration::new(0, 0)
        }
    }

    fn start(&mut self) {
        self.start = Instant::now();
    }

    fn stop(&mut self) {
        self.end = Instant::now();
        self.elapsed = self.end.duration_since(self.start);
    }

    fn elapsed(&self) -> Duration {
        self.elapsed
    }
}

pub struct PerfMeter {
    timers: HashMap<PerfMeterValue, Timer>
}

impl PerfMeter {
    pub fn new() -> Self {
        let mut timers = HashMap::new();
        timers.insert(PerfMeterValue::IngestionWritingSymbols, Timer::new());
        timers.insert(PerfMeterValue::IngestionWritingEdges, Timer::new());
        timers.insert(PerfMeterValue::IngestionReadingOne, Timer::new());
        timers.insert(PerfMeterValue::DigestionToDatabase, Timer::new());
        timers.insert(PerfMeterValue::DatabaseReadingOne, Timer::new());
        PerfMeter { timers }
    }

    pub fn start(&mut self, value: PerfMeterValue) {
        if let Some(timer) = self.timers.get_mut(&value) {
            timer.start();
        }
    }

    pub fn stop(&mut self, value: PerfMeterValue) {
        if let Some(timer) = self.timers.get_mut(&value) {
            timer.stop();
        }
    }

    fn elapsed(&self, value: PerfMeterValue) -> Duration {
        if let Some(timer) = self.timers.get(&value) {
            timer.elapsed()
        } else {
            Duration::new(0, 0)
        }
    }

    pub fn display(&self) {
    let order = [
        PerfMeterValue::IngestionWritingSymbols,
        PerfMeterValue::IngestionWritingEdges,
        PerfMeterValue::IngestionReadingOne,
        PerfMeterValue::DigestionToDatabase,
        PerfMeterValue::DatabaseReadingOne,
    ];
    for value in order {
        if let Some(timer) = self.timers.get(&value) {
            println!("{:?}: {:?}", value, timer.elapsed());
        }
    }
    }
}