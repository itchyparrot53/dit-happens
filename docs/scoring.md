# Scoring

Points follow RufzXP, so your scores mean the same in both. The formula was worked out by observing results shown by RufzXP 1.1.2, not from its code. It gives exactly the same points for all 218 calls in [`reference-data`](../reference-data), and every build checks this.

```
maximum = floor( 0.11556975 × WPM² × √(length + 2) )

time    = 1 / (1 + ln(1 + seconds / 30))

points  = 0                                                      if more than half is wrong
          floor( maximum × time / (1 + errors)² / (2 if heard again, else 1) )   otherwise
```

| Factor | Effect |
|---|---|
| Speed | Twice the speed is worth four times the points |
| Length | Longer calls are worth a little more |
| Errors | One error leaves a quarter of the points, two leave a ninth |
| Time to answer | A second costs about 3%, ten seconds about 22% |
| Hear again | Half |

**Errors are counted by position:** the first character is compared with the first, the second with the second, and so on. If you leave one out near the start, everything after it counts as wrong. The app shows separately what you really misheard.

**The clock** starts when the call ends.

## Speeds

Speeds come from a fixed list, and each answer moves you one step. Starting from 200 WPM (or 1000 characters per minute):

```
faster = max(speed + 1, round(speed × 1.03))
slower = min(speed − 1, round(speed ÷ 1.03))
```

The WPM and CPM lists differ slightly, because of rounding.

## What isn't confirmed

The recorded calls were between 41 and 76 WPM, all in WPM. CPM and other speeds use the same formula but haven't been compared with RufzXP. If you find a difference, please [report it](../../../issues/new/choose).
