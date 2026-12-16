use runes_core::{Direction, Grid, GridBank, Hop, Symbol};

#[test]
fn published_instruction_walks_land_on_the_recorded_cells_and_reverse() {
    let seed = std::array::from_fn(|i| i as u8);
    let grid = Grid::from_seed(&seed, 0).unwrap();
    let cells = *grid.cells();
    let bank = GridBank::new(vec![grid]).unwrap();
    let fixture = include_str!("../instructions/example.walks");
    for line in fixture.lines().filter(|line| !line.starts_with('#')) {
        let mut fields = line.split_whitespace();
        let input_id: u8 = fields.next().unwrap().parse().unwrap();
        let start: usize = fields.next().unwrap().parse().unwrap();
        let end: usize = fields.next().unwrap().parse().unwrap();
        let output_id: u8 = fields.next().unwrap().parse().unwrap();
        let hops: Vec<_> = fields
            .map(|field| {
                let (dir, dist) = field.split_once(':').unwrap();
                Hop {
                    grid: 0,
                    direction: Direction::ALL[dir.parse::<usize>().unwrap() - 1],
                    distance: dist.parse().unwrap(),
                }
            })
            .collect();
        assert_eq!(cells[start], input_id);
        assert_eq!(cells[end], output_id);
        let input = Symbol::from_id(input_id).unwrap();
        let output = Symbol::from_id(cells[end]).unwrap();
        assert_eq!(bank.forward(input, &hops).unwrap(), output);
        assert_eq!(bank.inverse(output, &hops).unwrap(), input);
    }
}
