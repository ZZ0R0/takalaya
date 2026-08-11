use crate::perfmeter::{PerfMeter, PerfMeterValue};
use crate::ingestor::Ingestor;



pub struct Takalaya {
    starts:  Vec<u32>,
    targets: Vec<u32>,
    roles:   Vec<u32>,
    weights: Vec<f32>,
}


impl Takalaya {
    pub fn new() -> Self {
        Takalaya {
            starts:  Vec::new(),
            targets: Vec::new(),
            roles:   Vec::new(),
            weights: Vec::new(),
        }
    }



    pub fn digest(&mut self, perfmeter: &mut PerfMeter, ingestor: &Ingestor) {
        perfmeter.start(PerfMeterValue::DigestionToDatabase);
        self.starts.push(0);
        for source in ingestor.edges.iter() {
            for &(target, role, weight) in source.iter() {
                self.targets.push(target);
                self.roles.push(role);
                self.weights.push(weight);
            }
            self.starts.push(self.targets.len() as u32);
        }
        perfmeter.stop(PerfMeterValue::DigestionToDatabase);

    }


    pub fn read_one(&self, id: usize) -> (&[u32], &[u32], &[f32]) {
        let (a, b) = (self.starts[id] as usize, self.starts[id + 1] as usize);
        (&self.targets[a..b], &self.roles[a..b], &self.weights[a..b])
    }
}