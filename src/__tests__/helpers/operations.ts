import type { Operation } from "../../lib/command-replies.js";

type Merge = Extract<Operation, { readonly kind: "merge" }>;
type Rebase = Extract<Operation, { readonly kind: "rebase" }>;

export function aMerge(parts: Partial<Merge> = {}): Merge {
	return { kind: "merge", source: "feature", target: "main", ...parts };
}

export function aRebase(parts: Partial<Rebase> = {}): Rebase {
	return {
		kind: "rebase",
		branch: "feature",
		onto: {
			commit: "7d6008b2c4e1f0a9b8c7d6e5f4a3b2c1d0e9f8a7",
			branch: "main",
		},
		commit: {
			oid: "548d47a3c5c76b8d894ba91c2d3e4f5061728394",
			summary: "reword the parser",
		},
		progress: { step: 2, of: 5 },
		message: null,
		...parts,
	};
}
