# Results recorded from RufzXP

`attempts.csv` has 218 calls with the points RufzXP 1.1.2 gave for them. The tests use it to check that our scoring is the same.

**The callsigns are not real.** RufzXP sends the calls of real people, so in each row every letter was swapped for another letter, and every digit for another digit. The swap is random and different for each row. It is the same in `sent` and `received`, so lengths, errors and points are unchanged.

| Column | Meaning |
|---|---|
| `attempt`, `call_no` | Which run, and which call in it |
| `sent`, `received` | What was sent and typed, disguised as above |
| `errors` | Characters wrong, by position |
| `wpm`, `dot_ms` | Speed, and the length of a dot |
| `elapsed_ms` | Time to answer |
| `max_points`, `gained_points` | Points possible, and points given |
| `freq_hz` | Pitch |
| `replayed` | Whether it was heard again with F6 |
