export interface Commit {
	readonly oid: string;
	readonly parents: readonly { readonly lane: number }[];
	readonly "quoted name"?: string;
	readonly [lane: number]: string;
	readonly refs: ReadonlyArray<string>;
	readonly byLane: ReadonlyMap<number, ReadonlySet<string>>;
	readonly widths: Readonly<Record<string, number>>;
	readonly onhide: (hidden: ReadonlySet<string>) => Set<string>;
	readonly tips: () => string[];
	hydrate(): void;
}

export type Row = Commit & { readonly at: number };

export function drawn(row: { at: number }): { line: number } {
	return { line: row.at };
}

declare global {
	interface Window {
		oid: string;
	}
}
