use crate::symbols::Symbols;
use crate::ingestor::Ingestor;
use crate::perfmeter::{PerfMeter, PerfMeterValue};
use rand::rngs::StdRng;
use rand::RngExt;   // rand 0.10: random() / random_range() vivent sur RngExt, pas Rng



pub struct Generator {
    rng: StdRng,
}


impl Generator {
    pub fn new(rng: StdRng) -> Self {
        Generator {
            rng,
        }
    }

    pub fn generate_symbols(&mut self, perfmeter: &mut PerfMeter, n: usize, symbols: &mut Symbols){
        perfmeter.start(PerfMeterValue::IngestionWritingSymbols);
        for _ in 0..n {
            let symbol_name_id = self.rng.random::<u32>();
            symbols.intern(format!("symbol_{}", symbol_name_id).as_str());
        }
        perfmeter.stop(PerfMeterValue::IngestionWritingSymbols);
    }

    pub fn generate_ingested(&mut self, perfmeter: &mut PerfMeter, n: usize, ingestor: &mut Ingestor){
        perfmeter.start(PerfMeterValue::IngestionWritingEdges);
        for _ in 0..n {
            let source = self.rng.random_range(0..10000);
            let target = self.rng.random_range(0..10000);
            let role = self.rng.random_range(0..10000);
            let weight = self.rng.random::<f32>();
            ingestor.ingest(source, target, role, weight);
        }
        perfmeter.stop(PerfMeterValue::IngestionWritingEdges);
    }
}
