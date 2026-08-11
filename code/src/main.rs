mod symbols;
mod perfmeter;
mod ingestor;
mod database;
mod generator;
//mod explorer;
//mod storage;

use crate::generator::Generator;
use crate::perfmeter::{PerfMeter, PerfMeterValue};
use crate::symbols::Symbols;
use crate::ingestor::Ingestor;
use crate::database::Takalaya;
use rand::SeedableRng;   // seed_from_u64()
use rand::RngExt;        // rand 0.10: random_range() vit sur RngExt, pas Rng

fn main(){
    let rng = rand::rngs::StdRng::seed_from_u64(42);

    let mut perfmeter = PerfMeter::new();

    let mut symbols = Symbols::new();
    let mut ingestor = Ingestor::new();
    let mut database = Takalaya::new();

    let mut generator = Generator::new(rng);

    let mut rng_bench = rand::rng();   // rng à part pour les boucles de bench (le rng d'origine est parti dans le generator)

    generator.generate_symbols(&mut perfmeter, 10000, &mut symbols);
    generator.generate_ingested(&mut perfmeter, 100000, &mut ingestor);


    perfmeter.start(PerfMeterValue::IngestionReadingOne);
    for _ in 0..100000 {
        let symbol_id = rng_bench.random_range(0..10000);
        let _ = ingestor.read_one(symbol_id);
    }
    perfmeter.stop(PerfMeterValue::IngestionReadingOne);

    database.digest(&mut perfmeter, &mut ingestor);

    perfmeter.start(PerfMeterValue::DatabaseReadingOne);
    for _ in 0..100000 {
        let symbol_id = rng_bench.random_range(0..10000);
        let _ = database.read_one(symbol_id);
    }
    perfmeter.stop(PerfMeterValue::DatabaseReadingOne);

    perfmeter.display();
}