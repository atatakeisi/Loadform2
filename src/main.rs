fn main() {
    println!(
        "{}",
        slo::run(&std::io::read_to_string(std::io::stdin()).unwrap())
    )
}
