import { describe, expect, it } from "vitest";
import { benchmarkOf, NormalizeError, normalize } from "./bench-normalize.js";
import recordedRun from "./fixtures/bench-33125031901.txt?raw";

function bench(name: string, value: string, deviation = "1"): string {
	return `test ${name} ... bench: ${value} ns/iter (+/- ${deviation})`;
}

function expectNormalizeError(input: string, message: string): void {
	const act = () => normalize(input);
	expect(act).toThrowError(NormalizeError);
	expect(act).toThrowError(new NormalizeError(message));
}

const CALIBRATIONS = [
	bench("calibration/syntect-v1", "2,000,000"),
	bench("calibration/git2-v1", "500,000"),
	bench("calibration/worktree-v1", "250,000"),
	bench("calibration/staging-v1", "500,000"),
].join("\n");

describe("normalize", () => {
	it("divides each benchmark by its class calibration", () => {
		const input = `${CALIBRATIONS}\n${bench("enrich_ts_new_perfile", "8,000,000")}`;

		const output = normalize(input);

		expect(output).toContain(
			"test norm/syntect-v1/enrich_ts_new_perfile ... bench: 4000000 ns/iter",
		);
	});

	it("divides a git2-class benchmark by the git2 calibration", () => {
		const input = `${CALIBRATIONS}\n${bench("snapshot/10k", "1,500,000")}`;

		const output = normalize(input);

		expect(output).toContain(
			"test norm/git2-v1/snapshot/10k ... bench: 3000000 ns/iter",
		);
	});

	it("normalizes staging against index writes instead of worktree reads", () => {
		const input = [CALIBRATIONS, bench("stage_hunk_inner", "1,000,000")].join(
			"\n",
		);

		const output = normalize(input);

		expect(output).toBe(
			"test norm/staging-v1/stage_hunk_inner ... bench: 2000000 ns/iter (+/- 2)",
		);
	});

	it("starts a new staging series without resetting worktree history", () => {
		const input = [
			CALIBRATIONS.replace("calibration/staging-v1", "calibration/staging-v2"),
			bench("stage_hunk_inner", "1,000,000"),
			bench("get_status_inner", "250,000"),
		].join("\n");

		const output = normalize(input);

		expect(output.split("\n")).toEqual([
			"test norm/staging-v2/stage_hunk_inner ... bench: 2000000 ns/iter (+/- 2)",
			"test norm/worktree-v1/get_status_inner ... bench: 1000000 ns/iter (+/- 4)",
		]);
	});

	it.each([
		"diff_unstaged_inner",
		"get_status_inner",
		"ipc_round_trip/diff_unstaged",
	])("puts $name in the fresh working-tree series", (name) => {
		const input = `${CALIBRATIONS}\n${bench(name, "500,000")}`;

		const output = normalize(input);

		expect(output).toBe(
			`test norm/worktree-v1/${name} ... bench: 2000000 ns/iter (+/- 4)`,
		);
	});

	it.each(["ipc_round_trip/get_commit_graph", "ipc_round_trip/list_refs"])(
		"keeps $name in the git2 series",
		(name) => {
			const input = `${CALIBRATIONS}\n${bench(name, "1,000,000")}`;

			const output = normalize(input);

			expect(output).toBe(
				`test norm/git2-v1/${name} ... bench: 2000000 ns/iter (+/- 2)`,
			);
		},
	);

	it("scales the deviation by the same factor as the value", () => {
		const input = `${CALIBRATIONS}\n${bench("get_status_inner", "250,000", "5,000")}`;

		const output = normalize(input);

		expect(output).toBe(
			"test norm/worktree-v1/get_status_inner ... bench: 1000000 ns/iter (+/- 20000)",
		);
	});

	it("drops the calibration benchmarks from the output", () => {
		const output = normalize(
			`${CALIBRATIONS}\n${bench("list_refs_inner", "500,000")}`,
		);

		expect(output).not.toContain("calibration/");
	});

	it("drops an excluded benchmark", () => {
		const output = normalize(
			`${CALIBRATIONS}\n${bench("reviewdb_draft_write", "36,000")}`,
		);

		expect(output).not.toContain("reviewdb_draft_write");
	});

	it("gates walked visibility toggles and drops cached toggles", () => {
		const input = [
			CALIBRATIONS,
			bench("toggle_visibility/walk/1k", "1,000,000"),
			bench("toggle_visibility/cached/1k", "1,707,376"),
			bench("toggle_visibility/walk/10k", "2,000,000"),
			bench("toggle_visibility/cached/10k", "25,627,348"),
		].join("\n");

		const output = normalize(input);

		expect(output.split("\n")).toEqual([
			"test norm/git2-v1/toggle_visibility/walk/1k ... bench: 2000000 ns/iter (+/- 2)",
			"test norm/git2-v1/toggle_visibility/walk/10k ... bench: 4000000 ns/iter (+/- 2)",
		]);
	});

	it("ignores lines that are not benchmark results", () => {
		const input = `Running benches/bench_commands/main.rs\n${CALIBRATIONS}\n\n${bench("list_refs_inner", "500,000")}`;

		const output = normalize(input);

		expect(output.split("\n")).toEqual([
			"test norm/git2-v1/list_refs_inner ... bench: 1000000 ns/iter (+/- 2)",
		]);
	});

	describe("when a calibration benchmark is missing", () => {
		it("throws NormalizeError naming the calibration", () => {
			const input = `${bench("calibration/git2-v1", "500,000")}\n${bench("list_refs_inner", "500,000")}`;

			expectNormalizeError(
				input,
				"calibration/syntect-* is absent from the benchmark output",
			);
		});

		it("throws NormalizeError naming the working-tree calibration", () => {
			const input = [
				bench("calibration/syntect-v1", "2,000,000"),
				bench("calibration/git2-v1", "500,000"),
				bench("get_status_inner", "500,000"),
			].join("\n");

			expectNormalizeError(
				input,
				"calibration/worktree-* is absent from the benchmark output",
			);
		});

		it("throws NormalizeError naming the staging calibration", () => {
			const input = [
				bench("calibration/syntect-v1", "2,000,000"),
				bench("calibration/worktree-v1", "250,000"),
				bench("calibration/git2-v1", "500,000"),
				bench("stage_hunk_inner", "1,000,000"),
			].join("\n");

			expectNormalizeError(
				input,
				"calibration/staging-* is absent from the benchmark output",
			);
		});
	});

	describe("when calibration generations overlap", () => {
		it.each(["worktree", "staging"])(
			"rejects two generations for the %s workload",
			(workload) => {
				const input = `${CALIBRATIONS}\n${bench(`calibration/${workload}-v2`, "250,000")}`;

				expectNormalizeError(
					input,
					`calibration/${workload}-* appears more than once in the benchmark output`,
				);
			},
		);
	});

	describe("when a calibration id holds a slash", () => {
		it("throws NormalizeError, since the series could not be told from the benchmark", () => {
			const input = CALIBRATIONS.replace(
				"calibration/git2-v1",
				"calibration/git2-v1/objects",
			);

			expectNormalizeError(
				input,
				"calibration/git2-v1/objects holds a slash in its id",
			);
		});
	});

	describe("when a benchmark belongs to no class", () => {
		it("throws NormalizeError naming the benchmark", () => {
			const input = `${CALIBRATIONS}\n${bench("brand_new_inner", "1,000")}`;

			expectNormalizeError(
				input,
				"brand_new_inner belongs to no class and is not excluded",
			);
		});
	});

	describe("when the input is a CI run recorded before the calibrations existed", () => {
		it("reports the missing calibration, having classified every benchmark in it", () => {
			expectNormalizeError(
				recordedRun,
				"calibration/syntect-* is absent from the benchmark output",
			);
		});
	});
});

describe("benchmarkOf", () => {
	it("recovers the benchmark name from the series name normalize emits", () => {
		const output = normalize(
			`${CALIBRATIONS}\n${bench("snapshot/10k", "1,500,000")}`,
		);
		const name = output.split(" ")[1];

		expect(benchmarkOf(name)).toBe("snapshot/10k");
	});
});
