# Metis: per-phone tuning

Metis measures how fast Athena runs on this phone and sets what it can tune. For now that is the
number of threads llama.cpp uses.

```sh
sudo metis tune                     # the smallest downloaded catalog model
sudo metis tune --model lfm2.5-1.2b
```

`metis tune` runs `llama-bench` with the settings Athena serves with (flash attention, q8_0 KV
cache), 128 prompt tokens and 64 generated, three repeats, at 4 threads up to the number of cores.
It runs while the phone's other services run, Thoth included, because that is the load Athena
shares the cores with.

It keeps the thread count with the fastest generation, which is what a person waits for. Counts
within 3% of it are equal within measurement noise; of those, the fastest prompt reading wins. The
result goes to `/etc/pantheon/athena.conf` with the measurements as comments, and Metis restarts
`pantheon-athena.service`, which passes `-t ${THREADS}` to `llama-server`. Without the file,
`THREADS=-1` lets llama.cpp choose (all cores).

## On the F13 (2026-12-22)

Qwen3.5 0.8B Q4_0, tokens per second, with Thoth listening:

| Threads | Prompt | Generation |
|---|---|---|
| 4 | 32.8 | 10.8 |
| 5 | 38.3 | 11.5 |
| 6 | 45.4 | 12.2 |
| 7 | 49.9 | 12.6 |
| 8 | 43.7 | 9.5 |

Thoth's keyword spotter keeps about 28% of one core busy. With all eight cores, llama.cpp's
threads wait on the one Thoth shares, and generation drops by a quarter; with Thoth stopped, 7 and
8 threads were equal (12.9 tokens/s). Metis chose 7. A chat through Hermes then generated 12.1
tokens/s, against 9.5 at llama.cpp's default. The run took 153 s and warmed the phone from 42 °C.

The router passes `-t` on to the server it starts for each model (`--threads 7` in the child's
command line).

## Next

- Measure again after five minutes of load, when the phone has warmed and may run slower.
- Tune other settings the same way: flash attention, KV cache type, context size.
- Write the results as a report porters can add to the device table.
