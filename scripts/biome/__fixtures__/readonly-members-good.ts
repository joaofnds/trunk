export interface Commit {
	readonly oid: string;
	readonly parents: readonly { readonly lane: number }[];
	readonly "quoted name"?: string;
	readonly [lane: number]: string;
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
