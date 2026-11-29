# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 12:14:59 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**PASS**（cargo exit 0）
- 构建耗时：2.2 s
- 运行耗时：41 s
- 串行执行：`RUST_TEST_THREADS=1`（避免性能探针互相抢 CPU）
- 失败用例总数（解析 `test result:` 行）：0

## 命令

```text
cargo test --workspace --release --no-run
cargo test --workspace --release -- --ignored --nocapture
```

## 探针结果行

- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 295 filtered out; finished in 0.10s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 377 filtered out; finished in 0.07s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.33s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.00s`
- `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1497 filtered out; finished in 34.19s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`

## 输出尾部（最后 120 行）

```text
PROBE name=perf_index_subsegments metric=index_sum_p95 value=5155.30 unit=us scope=19999
40005,1600.00,1867.50,4797.40,6071.80,1592.40,1867.80,0.00,0.10,7989.80,9807.20,19.0,61.9,19.0,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=9807.20 unit=us scope=40005
ok
test app_tests::render::perf_keystroke_attribution ... # segments: core_apply_reparse=Editor::apply->Session::apply; index_rebuild=App::refresh_index（含 recompute_geometry + refresh_stats）; dirty_layout=App::ensure_block（真实缓存查询+排版）; rasterize=LayoutEngine::rasterize（脏块）; frame_compose=App::render（真实 headless 帧合成，present 无 surface 不测）
doc_blocks,core_apply_reparse_p50_us,core_apply_reparse_p95_us,index_rebuild_p50_us,index_rebuild_p95_us,dirty_layout_p50_us,dirty_layout_p95_us,rasterize_p50_us,rasterize_p95_us,frame_compose_p50_us,frame_compose_p95_us,total_p95_us,index_share_pct
2002,82.40,96.20,184.60,238.40,78.90,131.90,145.80,259.60,637.40,831.00,1557.10,15.3
PROBE name=perf_keystroke_attribution metric=total_p95 value=1557.10 unit=us scope=2002
PROBE name=perf_keystroke_attribution metric=index_share value=15.3 unit=pct scope=2002
5005,200.70,366.10,487.40,913.10,92.40,151.90,157.60,404.90,749.70,974.20,2810.20,32.5
PROBE name=perf_keystroke_attribution metric=total_p95 value=2810.20 unit=us scope=5005
PROBE name=perf_keystroke_attribution metric=index_share value=32.5 unit=pct scope=5005
10003,751.90,998.10,1692.90,2269.80,105.70,199.20,150.40,406.40,976.00,1684.20,5557.70,40.8
PROBE name=perf_keystroke_attribution metric=total_p95 value=5557.70 unit=us scope=10003
PROBE name=perf_keystroke_attribution metric=index_share value=40.8 unit=pct scope=10003
19999,1302.40,1539.40,3429.30,4343.00,123.10,185.20,153.20,276.10,1464.90,1691.90,8035.60,54.0
PROBE name=perf_keystroke_attribution metric=total_p95 value=8035.60 unit=us scope=19999
PROBE name=perf_keystroke_attribution metric=index_share value=54.0 unit=pct scope=19999
40005,2634.10,3206.70,7040.80,8586.00,131.60,191.90,162.60,284.30,2272.80,2692.80,14961.70,57.4
PROBE name=perf_keystroke_attribution metric=total_p95 value=14961.70 unit=us scope=40005
PROBE name=perf_keystroke_attribution metric=index_share value=57.4 unit=pct scope=40005
ok
test app_tests::render::perf_keystroke_path ... perf_blocks=5005
perf_keystroke_ms_p50=1.135
perf_keystroke_ms_p95=1.505
perf_keystroke_ms_max=6.286
PROBE name=perf_keystroke_path metric=keystroke_p50 value=1.135 unit=ms
PROBE name=perf_keystroke_path metric=keystroke_p95 value=1.505 unit=ms
ok
test app_tests::view::perf_after_edit_breakdown ... after_warmup_cache_layouts=18
iter0_cache_size=17
iter1_cache_size=18
iter2_cache_size=18
iter3_cache_size=18
iter4_cache_size=18
peak_total_ms=18.933
peak_refresh_index_ms=14.924
peak_ensure_layouts_visible_ms=1.369
peak_ensure_block_ms=0.010
peak_ensure_tables_visible_ms=0.007
peak_recompute_geometry_ms=2.613
peak_scroll_to_caret_ms=0.010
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
p95_refresh_index_ms=2.131
p95_ensure_layouts_visible_ms=0.247
p95_recompute_geometry_ms=0.402
PROBE name=perf_after_edit_breakdown metric=peak_total_ms value=18.933 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_refresh_index_ms value=2.131 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_recompute_geometry_ms value=0.402 unit=ms
ok
test app_tests::view::perf_peak_breakdown ... peak_total_ms=15.734
peak_apply_ms=5.508
peak_after_edit_ms=1.188
peak_paint_ms=9.038
paint_spikes_gt5ms=1/500
after_edit_spikes_gt5ms=0/500
PROBE name=perf_peak_breakdown metric=peak_total_ms value=15.734 unit=ms
PROBE name=perf_peak_breakdown metric=peak_paint_ms value=9.038 unit=ms
ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1497 filtered out; finished in 34.19s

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