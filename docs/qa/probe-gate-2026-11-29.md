# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 15:57:50 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**PASS**（cargo exit 0）
- 构建耗时：4.4 s
- 运行耗时：50.5 s
- 串行执行：`RUST_TEST_THREADS=1`（避免性能探针互相抢 CPU）
- 失败用例总数（解析 `test result:` 行）：0

## 命令

```text
cargo test --workspace --release --no-run
cargo test --workspace --release -- --ignored --nocapture
```

## 探针结果行

- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 298 filtered out; finished in 0.14s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 377 filtered out; finished in 0.09s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.51s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 0.01s`
- `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1503 filtered out; finished in 42.24s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`

## 输出尾部（最后 120 行）

```text
PROBE name=perf_index_subsegments metric=index_sum_p95 value=4890.90 unit=us scope=19999
40005,1651.70,2262.20,4832.80,5850.80,1620.90,1940.30,0.00,0.10,8105.40,10053.40,22.5,58.2,19.3,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=10053.40 unit=us scope=40005
ok
test app_tests::render::perf_keystroke_attribution ... # segments: core_apply_reparse=Editor::apply->Session::apply; index_rebuild=App::refresh_index（含 recompute_geometry + refresh_stats）; dirty_layout=App::ensure_block（真实缓存查询+排版）; rasterize=LayoutEngine::rasterize（脏块）; frame_compose=App::render（真实 headless 帧合成，present 无 surface 不测）
doc_blocks,core_apply_reparse_p50_us,core_apply_reparse_p95_us,index_rebuild_p50_us,index_rebuild_p95_us,dirty_layout_p50_us,dirty_layout_p95_us,rasterize_p50_us,rasterize_p95_us,frame_compose_p50_us,frame_compose_p95_us,total_p95_us,index_share_pct
2002,89.40,114.00,187.00,250.00,81.20,125.40,159.90,287.30,631.70,791.90,1568.60,15.9
PROBE name=perf_keystroke_attribution metric=total_p95 value=1568.60 unit=us scope=2002
PROBE name=perf_keystroke_attribution metric=index_share value=15.9 unit=pct scope=2002
5005,196.20,250.80,481.40,587.60,84.80,145.40,161.10,294.30,757.60,951.50,2229.60,26.4
PROBE name=perf_keystroke_attribution metric=total_p95 value=2229.60 unit=us scope=5005
PROBE name=perf_keystroke_attribution metric=index_share value=26.4 unit=pct scope=5005
10003,735.40,1000.80,1680.20,2113.60,105.30,159.70,167.10,297.60,1000.30,1296.00,4867.70,43.4
PROBE name=perf_keystroke_attribution metric=total_p95 value=4867.70 unit=us scope=10003
PROBE name=perf_keystroke_attribution metric=index_share value=43.4 unit=pct scope=10003
19999,1353.00,1620.00,3497.60,4234.90,119.10,185.00,174.50,335.10,1479.20,1748.70,8123.70,52.1
PROBE name=perf_keystroke_attribution metric=total_p95 value=8123.70 unit=us scope=19999
PROBE name=perf_keystroke_attribution metric=index_share value=52.1 unit=pct scope=19999
40005,2666.60,3153.30,7075.20,8269.20,130.50,198.40,181.10,311.70,2312.50,2605.90,14538.50,56.9
PROBE name=perf_keystroke_attribution metric=total_p95 value=14538.50 unit=us scope=40005
PROBE name=perf_keystroke_attribution metric=index_share value=56.9 unit=pct scope=40005
ok
test app_tests::render::perf_keystroke_path ... perf_blocks=5005
perf_keystroke_ms_p50=1.061
perf_keystroke_ms_p95=1.377
perf_keystroke_ms_max=2.917
PROBE name=perf_keystroke_path metric=keystroke_p50 value=1.061 unit=ms
PROBE name=perf_keystroke_path metric=keystroke_p95 value=1.377 unit=ms
ok
test app_tests::view::perf_after_edit_breakdown ... after_warmup_cache_layouts=18
iter0_cache_size=17
iter1_cache_size=18
iter2_cache_size=18
iter3_cache_size=18
iter4_cache_size=18
peak_total_ms=4.021
peak_refresh_index_ms=3.328
peak_ensure_layouts_visible_ms=0.120
peak_ensure_block_ms=0.002
peak_ensure_tables_visible_ms=0.001
peak_recompute_geometry_ms=0.564
peak_scroll_to_caret_ms=0.005
peak_dirty_count=1
peak_visible_range_len=14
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
p95_refresh_index_ms=2.166
p95_ensure_layouts_visible_ms=0.244
p95_recompute_geometry_ms=0.396
PROBE name=perf_after_edit_breakdown metric=peak_total_ms value=4.021 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_refresh_index_ms value=2.166 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_recompute_geometry_ms value=0.396 unit=ms
ok
test app_tests::view::perf_peak_breakdown ... peak_total_ms=5.979
peak_apply_ms=2.601
peak_after_edit_ms=0.564
peak_paint_ms=2.813
paint_spikes_gt5ms=0/500
after_edit_spikes_gt5ms=0/500
PROBE name=perf_peak_breakdown metric=peak_total_ms value=5.979 unit=ms
PROBE name=perf_peak_breakdown metric=peak_paint_ms value=2.813 unit=ms
ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1503 filtered out; finished in 42.24s

[1m[92m     Running[0m tests\boundary_guard.rs (target\release\deps\boundary_guard-e7e2d00702e26d8d.exe)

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