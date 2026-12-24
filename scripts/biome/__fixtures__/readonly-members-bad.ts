export interface Commit {
	oid: string; // mutable
	readonly parents: readonly {
		lane: number; // mutable
	}[];
	"quoted name"?: string; // mutable
	readonlyish: boolean; // mutable
	readonly refs: string[]; // mutable
	readonly lanes: readonly number[][]; // mutable
	readonly notes: (string | null)[] | null; // mutable
	readonly byLane: Map<number, string>; // mutable
	readonly hidden?: Set<string>; // mutable
	readonly widths: Record<string, number>; // mutable
	readonly files: Array<string>; // mutable
	readonly folds: ReadonlyMap<string, Set<number>>; // mutable
	readonly onmove: (lanes: Set<number>) => void; // mutable
}

export type Row = Commit & {
	at: number; // mutable
};

export type Answer =
	| { readonly kind: "none" }
	| {
			readonly kind: "one";
			oid: string; // mutable
	  };
