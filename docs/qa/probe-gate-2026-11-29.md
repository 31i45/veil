# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 13:02:35 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**PASS**（cargo exit 0）
- 构建耗时：2.2 s
- 运行耗时：38.9 s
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
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.27s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.00s`
- `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1499 filtered out; finished in 32.65s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`

## 输出尾部（最后 120 行）

```text
PROBE name=perf_index_subsegments metric=index_sum_p95 value=4249.90 unit=us scope=19999
40005,1614.40,1810.70,4675.70,5097.30,1573.50,1710.40,0.00,0.10,7863.60,8618.50,21.0,59.1,19.8,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=8618.50 unit=us scope=40005
ok
test app_tests::render::perf_keystroke_attribution ... # segments: core_apply_reparse=Editor::apply->Session::apply; index_rebuild=App::refresh_index（含 recompute_geometry + refresh_stats）; dirty_layout=App::ensure_block（真实缓存查询+排版）; rasterize=LayoutEngine::rasterize（脏块）; frame_compose=App::render（真实 headless 帧合成，present 无 surface 不测）
doc_blocks,core_apply_reparse_p50_us,core_apply_reparse_p95_us,index_rebuild_p50_us,index_rebuild_p95_us,dirty_layout_p50_us,dirty_layout_p95_us,rasterize_p50_us,rasterize_p95_us,frame_compose_p50_us,frame_compose_p95_us,total_p95_us,index_share_pct
2002,88.10,140.40,187.80,239.50,79.10,133.80,142.40,265.40,654.80,846.60,1625.70,14.7
PROBE name=perf_keystroke_attribution metric=total_p95 value=1625.70 unit=us scope=2002
PROBE name=perf_keystroke_attribution metric=index_share value=14.7 unit=pct scope=2002
5005,208.90,347.60,477.40,670.90,89.20,142.90,147.10,266.70,754.20,910.20,2338.30,28.7
PROBE name=perf_keystroke_attribution metric=total_p95 value=2338.30 unit=us scope=5005
PROBE name=perf_keystroke_attribution metric=index_share value=28.7 unit=pct scope=5005
10003,713.90,811.90,1661.80,1855.20,95.40,157.90,145.90,263.80,965.50,1192.80,4281.60,43.3
PROBE name=perf_keystroke_attribution metric=total_p95 value=4281.60 unit=us scope=10003
PROBE name=perf_keystroke_attribution metric=index_share value=43.3 unit=pct scope=10003
19999,1306.10,1486.50,3397.10,3673.80,122.30,171.70,156.90,278.40,1448.40,1636.50,7246.90,50.7
PROBE name=perf_keystroke_attribution metric=total_p95 value=7246.90 unit=us scope=19999
PROBE name=perf_keystroke_attribution metric=index_share value=50.7 unit=pct scope=19999
40005,2591.40,2966.40,6941.70,7373.80,125.70,180.70,161.10,280.70,2251.70,2455.90,13257.50,55.6
PROBE name=perf_keystroke_attribution metric=total_p95 value=13257.50 unit=us scope=40005
PROBE name=perf_keystroke_attribution metric=index_share value=55.6 unit=pct scope=40005
ok
test app_tests::render::perf_keystroke_path ... perf_blocks=5005
perf_keystroke_ms_p50=1.101
perf_keystroke_ms_p95=1.410
perf_keystroke_ms_max=1.953
PROBE name=perf_keystroke_path metric=keystroke_p50 value=1.101 unit=ms
PROBE name=perf_keystroke_path metric=keystroke_p95 value=1.410 unit=ms
ok
test app_tests::view::perf_after_edit_breakdown ... after_warmup_cache_layouts=18
iter0_cache_size=17
iter1_cache_size=18
iter2_cache_size=18
iter3_cache_size=18
iter4_cache_size=18
peak_total_ms=3.595
peak_refresh_index_ms=3.086
peak_ensure_layouts_visible_ms=0.172
peak_ensure_block_ms=0.001
peak_ensure_tables_visible_ms=0.001
peak_recompute_geometry_ms=0.334
peak_scroll_to_caret_ms=0.001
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
p95_refresh_index_ms=1.975
p95_ensure_layouts_visible_ms=0.228
p95_recompute_geometry_ms=0.395
PROBE name=perf_after_edit_breakdown metric=peak_total_ms value=3.595 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_refresh_index_ms value=1.975 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_recompute_geometry_ms value=0.395 unit=ms
ok
test app_tests::view::perf_peak_breakdown ... peak_total_ms=3.125
peak_apply_ms=2.050
peak_after_edit_ms=0.201
peak_paint_ms=0.875
paint_spikes_gt5ms=0/500
after_edit_spikes_gt5ms=0/500
PROBE name=perf_peak_breakdown metric=peak_total_ms value=3.125 unit=ms
PROBE name=perf_peak_breakdown metric=peak_paint_ms value=0.875 unit=ms
ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1499 filtered out; finished in 32.65s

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