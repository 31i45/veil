# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 08:25:20 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**FAIL**（cargo exit 101）
- 构建耗时：15.3 s
- 运行耗时：36.9 s
- 串行执行：`RUST_TEST_THREADS=1`（避免性能探针互相抢 CPU）
- 失败用例总数（解析 `test result:` 行）：1

## 命令

```text
cargo test --workspace --release --no-run
cargo test --workspace --release -- --ignored --nocapture
```

## 探针结果行

- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 288 filtered out; finished in 0.11s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 377 filtered out; finished in 0.06s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.31s`
- `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s`
- `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 0.00s`
- `test result: FAILED. 13 passed; 1 failed; 0 ignored; 0 measured; 1483 filtered out; finished in 31.86s`

## 输出尾部（最后 120 行）

```text
PROBE name=perf_huge_block metric=edit_p95 value=57.481 unit=ms scope=1mb
PROBE name=perf_huge_block metric=tail_p95 value=48.760 unit=ms scope=1mb
huge_mb=2 app_ms=30.389 edit_p50=58.811 edit_p95=85.380 tail_p50=55.769 tail_p95=66.100 budget=80

thread 'app_tests::render::perf_huge_block' (17104) panicked at crates\veil-ui\src\app_tests\render.rs:2330:9:
2MB 首键 p95 85.4ms 超回归上限 80ms（regression ceiling，非目标值）
PROBE name=perf_huge_block metric=app_ms value=30.389 unit=ms scope=2mb
PROBE name=perf_huge_block metric=edit_p95 value=85.380 unit=ms scope=2mb
PROBE name=perf_huge_block metric=tail_p95 value=66.100 unit=ms scope=2mb
FAILED
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
test app_tests::render::perf_huge_scroll ... huge_scroll vp=800x544 doc_h=20156 block_h=20064 scroll=19612 nonbg=84898
PROBE name=perf_huge_scroll metric=nonbg value=84898 unit=px
PROBE name=perf_huge_scroll metric=doc_height value=20156.0 unit=px
ok
test app_tests::render::perf_index_subsegments ... # index subsegments: blocks_enum=App::blocks_enum; geom_fill=App::geom_fill;recompute=App::recompute_geometry; stats=App::refresh_stats
doc_blocks,blocks_enum_p50_us,blocks_enum_p95_us,geom_fill_p50_us,geom_fill_p95_us,recompute_p50_us,recompute_p95_us,stats_p50_us,stats_p95_us,index_sum_p50_us,index_sum_p95_us,blocks_enum_share_pct,geom_fill_share_pct,recompute_share_pct,stats_share_pct
2002,37.00,44.80,131.20,146.90,70.40,82.20,0.00,0.10,238.60,274.00,16.4,53.6,30.0,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=274.00 unit=us scope=2002
5005,104.60,248.10,519.10,589.60,182.60,209.80,0.00,0.10,806.30,1047.60,23.7,56.3,20.0,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=1047.60 unit=us scope=5005
10003,433.50,570.30,1209.60,1774.30,402.30,558.90,0.00,0.10,2045.40,2903.60,19.6,61.1,19.2,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=2903.60 unit=us scope=10003
19999,890.70,1048.80,2458.70,2880.70,824.10,947.80,0.00,0.10,4173.50,4877.40,21.5,59.1,19.4,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=4877.40 unit=us scope=19999
40005,1744.40,2109.80,5003.50,6280.70,1664.70,1956.00,0.00,0.10,8412.60,10346.60,20.4,60.7,18.9,0.0
PROBE name=perf_index_subsegments metric=index_sum_p95 value=10346.60 unit=us scope=40005
ok
test app_tests::render::perf_keystroke_attribution ... # segments: core_apply_reparse=Editor::apply->Session::apply; index_rebuild=App::refresh_index（含 recompute_geometry + refresh_stats）; dirty_layout=App::ensure_block（真实缓存查询+排版）; rasterize=LayoutEngine::rasterize（脏块）; frame_compose=App::render（真实 headless 帧合成，present 无 surface 不测）
doc_blocks,core_apply_reparse_p50_us,core_apply_reparse_p95_us,index_rebuild_p50_us,index_rebuild_p95_us,dirty_layout_p50_us,dirty_layout_p95_us,rasterize_p50_us,rasterize_p95_us,frame_compose_p50_us,frame_compose_p95_us,total_p95_us,index_share_pct
2002,88.40,104.70,189.30,243.40,79.70,131.60,145.00,255.50,635.90,780.10,1515.30,16.1
PROBE name=perf_keystroke_attribution metric=total_p95 value=1515.30 unit=us scope=2002
PROBE name=perf_keystroke_attribution metric=index_share value=16.1 unit=pct scope=2002
5005,218.50,391.30,513.20,1020.00,88.40,163.20,150.10,406.90,775.30,988.20,2969.60,34.3
PROBE name=perf_keystroke_attribution metric=total_p95 value=2969.60 unit=us scope=5005
PROBE name=perf_keystroke_attribution metric=index_share value=34.3 unit=pct scope=5005
10003,777.50,990.20,1767.40,2285.40,102.10,176.50,152.00,268.80,995.00,1442.80,5163.70,44.3
PROBE name=perf_keystroke_attribution metric=total_p95 value=5163.70 unit=us scope=10003
PROBE name=perf_keystroke_attribution metric=index_share value=44.3 unit=pct scope=10003
19999,1524.80,1961.40,3808.40,5053.30,122.80,179.50,155.20,284.60,1507.30,1946.00,9424.80,53.6
PROBE name=perf_keystroke_attribution metric=total_p95 value=9424.80 unit=us scope=19999
PROBE name=perf_keystroke_attribution metric=index_share value=53.6 unit=pct scope=19999
40005,2806.70,3352.40,7478.10,9604.30,131.20,185.90,160.20,287.80,2338.60,2615.50,16045.90,59.9
PROBE name=perf_keystroke_attribution metric=total_p95 value=16045.90 unit=us scope=40005
PROBE name=perf_keystroke_attribution metric=index_share value=59.9 unit=pct scope=40005
ok
test app_tests::render::perf_keystroke_path ... perf_blocks=5005
perf_keystroke_ms_p50=1.100
perf_keystroke_ms_p95=1.660
perf_keystroke_ms_max=9.578
PROBE name=perf_keystroke_path metric=keystroke_p50 value=1.100 unit=ms
PROBE name=perf_keystroke_path metric=keystroke_p95 value=1.660 unit=ms
ok
test app_tests::view::perf_after_edit_breakdown ... after_warmup_cache_layouts=18
iter0_cache_size=17
iter1_cache_size=18
iter2_cache_size=18
iter3_cache_size=18
iter4_cache_size=18
peak_total_ms=19.726
peak_refresh_index_ms=14.954
peak_ensure_layouts_visible_ms=1.242
peak_ensure_block_ms=0.010
peak_ensure_tables_visible_ms=0.006
peak_recompute_geometry_ms=3.501
peak_scroll_to_caret_ms=0.013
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
p95_refresh_index_ms=2.660
p95_ensure_layouts_visible_ms=0.247
p95_recompute_geometry_ms=0.462
PROBE name=perf_after_edit_breakdown metric=peak_total_ms value=19.726 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_refresh_index_ms value=2.660 unit=ms
PROBE name=perf_after_edit_breakdown metric=p95_recompute_geometry_ms value=0.462 unit=ms
ok
test app_tests::view::perf_peak_breakdown ... peak_total_ms=18.449
peak_apply_ms=5.863
peak_after_edit_ms=1.923
peak_paint_ms=10.664
paint_spikes_gt5ms=3/500
after_edit_spikes_gt5ms=0/500
PROBE name=perf_peak_breakdown metric=peak_total_ms value=18.449 unit=ms
PROBE name=perf_peak_breakdown metric=peak_paint_ms value=10.664 unit=ms
ok

failures:

failures:
    app_tests::render::perf_huge_block

test result: FAILED. 13 passed; 1 failed; 0 ignored; 0 measured; 1483 filtered out; finished in 31.86s

[1m[91merror[0m: test failed, to rerun pass `-p veil-ui --lib`
```