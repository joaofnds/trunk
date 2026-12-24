export interface Commit {
	oid: string; // mutable
	readonly parents: readonly {
		lane: number; // mutable
	}[];
	"quoted name"?: string; // mutable
	readonlyish: boolean; // mutable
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
