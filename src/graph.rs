use gix::ObjectId;

pub type Cell = (char, usize);

#[derive(Default)]
pub struct Graph {
    lanes: Vec<Option<ObjectId>>,
    pub rows: Vec<Vec<Cell>>,
}

impl Graph {
    pub fn clear(&mut self) {
        self.lanes.clear();
        self.rows.clear();
    }

    pub fn push(&mut self, id: ObjectId, parents: &[ObjectId]) {
        let col = match self.lanes.iter().position(|l| *l == Some(id)) {
            Some(i) => i,
            None => self.free_lane(),
        };
        let merging: Vec<usize> =
            (0..self.lanes.len()).filter(|&i| i != col && self.lanes[i] == Some(id)).collect();
        for &i in &merging {
            self.lanes[i] = None;
        }
        self.lanes[col] = parents.first().copied();
        let mut forks = Vec::new();
        for parent in parents.iter().skip(1) {
            let lane = match self.lanes.iter().position(|l| *l == Some(*parent)) {
                Some(i) => i,
                None => {
                    let i = self.free_lane();
                    self.lanes[i] = Some(*parent);
                    i
                }
            };
            forks.push(lane);
        }

        let width = self.lanes.len().max(col + 1).max(merging.iter().chain(&forks).max().map_or(0, |m| m + 1));
        let mut row: Vec<Cell> = vec![(' ', 0); width * 2];
        for (i, lane) in self.lanes.iter().enumerate() {
            if lane.is_some() && i != col && !forks.contains(&i) {
                row[i * 2] = ('│', i);
            }
        }
        for &i in merging.iter().chain(&forks) {
            let (lo, hi) = (i.min(col), i.max(col));
            for x in lo * 2 + 1..hi * 2 {
                row[x] = if row[x].0 == '│' { ('┼', i) } else { ('─', i) };
            }
            let merge = merging.contains(&i);
            row[i * 2] = (
                match (merge, i > col) {
                    (true, true) => '┘',
                    (true, false) => '└',
                    (false, true) => '┐',
                    (false, false) => '┌',
                },
                i,
            );
        }
        row[col * 2] = (if parents.len() > 1 { '■' } else { '▪' }, col);
        while self.lanes.last() == Some(&None) {
            self.lanes.pop();
        }
        while row.len() > 2 && row[row.len() - 1].0 == ' ' && row[row.len() - 2].0 == ' ' {
            row.truncate(row.len() - 2);
        }
        self.rows.push(row);
    }

    fn free_lane(&mut self) -> usize {
        match self.lanes.iter().position(Option::is_none) {
            Some(i) => i,
            None => {
                self.lanes.push(None);
                self.lanes.len() - 1
            }
        }
    }
}
