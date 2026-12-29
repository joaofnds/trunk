import type { SpecStep } from "../harness/host-client.js";

export function numberedCommits(count: number): SpecStep[] {
	return Array.from({ length: count }, (_, index) => ({
		step: "commit" as const,
		message: `commit ${index}`,
	}));
}
