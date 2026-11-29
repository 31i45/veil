# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 13:00:25 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**PASS**（cargo exit 0）
- 构建耗时：2.3 s
- 运行耗时：39.6 s
- 串行执行：`RUST_TEST_THREADS=1`（避免性能探针互相抢 CPU）
- 失败用例总数（解析 `test result:` 行）：0

## 命令

```text
cargo test --workspace --release --no-run
cargo test --workspace --release -- --ignored --nocapture
```

## 探针结果行

- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 297 filtered out; finished in 0.10s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 377 filtered out; finished in 0.06s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.32s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.00s`
- `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1499 filtered out; finished in 33.04s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`

## 输出尾部（最后 120 行）

```text
PROBE name=perf_index_subsegments metric=index_sum_p95 value=4129.60 unit=us scope=19999
40005,1636.40,1864.80,4730.30,5212.60,1588.70,1787.00,0.00,0.10,7955.40,8864.50,21.0,58.8,20.2,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=8864.50 unit=us scope=40005
ok
test app_tests::render::perf_keystroke_attribution ... # segments: core_apply_reparse=Editor::apply->Session::apply; index_rebuild=App::refresh_index（含 recompute_geometry + refresh_stats）; dirty_layout=App::ensure_block（真实缓存查询+排版）; rasterize=LayoutEngine::rasterize（脏块）; frame_compose=App::render（真实 headless 帧合成，present 无 surface 不测）
doc_blocks,core_apply_reparse_p50_us,core_apply_reparse_p95_us,index_rebuild_p50_us,index_rebuild_p95_us,dirty_layout_p50_us,dirty_layout_p95_us,rasterize_p50_us,rasterize_p95_us,frame_compose_p50_us,frame_compose_p95_us,total_p95_us,index_share_pct
2002,87.50,130.20,188.40,257.00,83.90,156.90,147.10,267.10,670.50,919.90,1731.10,14.8
PROBE name=perf_keystroke_attribution metric=total_p95 value=1731.10 unit=us scope=2002
PROBE name=perf_keystroke_attribution metric=index_share value=14.8 unit=pct scope=2002
5005,187.10,321.00,467.50,647.40,82.50,136.30,157.40,262.10,722.10,883.50,2250.30,28.8
PROBE name=perf_keystroke_attribution metric=total_p95 value=2250.30 unit=us scope=5005
PROBE name=perf_keystroke_attribution metric=index_share value=28.8 unit=pct scope=5005
10003,783.70,921.00,1779.60,2109.90,106.20,171.10,153.40,263.80,1019.70,1250.00,4715.80,44.7
PROBE name=perf_keystroke_attribution metric=total_p95 value=4715.80 unit=us scope=10003
PROBE name=perf_keystroke_attribution metric=index_share value=44.7 unit=pct scope=10003
19999,1282.00,1491.90,3400.70,3844.10,117.60,171.30,155.10,275.00,1447.90,1634.70,7417.00,51.8
PROBE name=perf_keystroke_attribution metric=total_p95 value=7417.00 unit=us scope=19999
PROBE name=perf_keystroke_attribution metric=index_share value=51.8 unit=pct scope=19999
40005,2649.00,3038.80,7037.20,7967.00,126.80,186.50,158.90,274.90,2287.70,2526.50,13993.70,56.9
PROBE name=perf_keystroke_attribution metric=total_p95 value=13993.70 unit=us scope=40005
PROBE name=perf_keystroke_attribution metric=index_share value=56.9 unit=pct scope=40005
ok
test app_tests::render::perf_keystroke_path ... perf_blocks=5005
perf_keystroke_ms_p50=1.097
perf_keystroke_ms_p95=1.446
perf_keystroke_ms_max=1.780
PROBE name=perf_keystroke_path metric=keystroke_p50 value=1.097 unit=ms
PROBE name=perf_keystroke_path metric=keystroke_p95 value=1.446 unit=ms
ok
test app_tests::view::perf_after_edit_breakdown ... after_warmup_cache_layouts=18
iter0_cache_size=17
iter1_cache_size=18
iter2_cache_size=18
iter3_cache_size=18
iter4_cache_size=18
peak_total_ms=7.014
peak_refresh_index_ms=6.353
peak_ensure_layouts_visible_ms=0.286
peak_ensure_block_ms=0.002
peak_ensure_tables_visible_ms=0.001
peak_recompute_geometry_ms=0.370
peak_scroll_to_caret_ms=0.002
peak_dirty_count=1
peak_visible_range_len=13
max_dirty_count=1
peak_missing_layouts=1
max_missing_layouts=1
iters_with_multi_missing=0/500
iter0_missing=1
iter1_missing=1
iter2_missing=1
iter3_missing=1
iter4_missing=1
iter5_missing=1
iter6_missing=1
iter7_missing=1
iter8_missing=1
iter9_missing=1
iter10_missing=1
iter11_missing=1
iter12_missing=1
iter13_missing=1
iter14_missing=1
iter15_missing=1
iter16_missing=1
iter17_missing=1
iter18_missing=1
iter19_missing=1
before_ids=[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]
after_ids=[10500, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]
ids_changed_in_visible_range=1
p95_refresh_index_ms=2.123
p95_ensure_layouts_visible_ms=0.241
p95_recompute_geometry_ms=0.411
PROBE name=perf_after_edit_breakdown metric=peak_total_ms value=7.014 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_refresh_index_ms value=2.123 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_recompute_geometry_ms value=0.411 unit=ms
ok
test app_tests::view::perf_peak_breakdown ... peak_total_ms=3.942
peak_apply_ms=2.991
peak_after_edit_ms=0.197
peak_paint_ms=0.754
paint_spikes_gt5ms=0/500
after_edit_spikes_gt5ms=0/500
PROBE name=perf_peak_breakdown metric=peak_total_ms value=3.942 unit=ms
PROBE name=perf_peak_breakdown metric=peak_paint_ms value=0.754 unit=ms
ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1499 filtered out; finished in 33.04s

[1m[92m     Running[0m tests\boundary_guard.rs (target\release\deps\boundary_guard-6e502945a3b87a34.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m veil

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m veil_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m veil_mermaid_offline

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m veil_ui

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```