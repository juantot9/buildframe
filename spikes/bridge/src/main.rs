//! Throwaway: can an adapter, a bridge and SQLite do the job without a server?

mod bench;
mod bridge;
mod picture;
mod steps;
mod store;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |at: usize| args.get(at).map_or("", |s| s.as_str());
    match arg(0) {
        "bridge" => bridge::run(),
        "send" => println!("{}", store::send(&store::open().unwrap(), arg(1), arg(2)).unwrap()),
        "steps" => steps::show(arg(1)),
        "bench-delivery" => bench::delivery(),
        "bench-writers" => bench::writer(arg(1).parse().unwrap()),
        "bench-pictures" => bench::pictures(arg(1)),
        _ => eprintln!("bridge | send <session> <text> | steps <session> | bench-delivery | bench-pictures <repo>"),
    }
}
