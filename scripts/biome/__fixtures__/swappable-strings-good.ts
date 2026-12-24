interface NamedTab {
	readonly tabId: string;
	readonly name: string;
}

export const rename = ({ tabId, name }: NamedTab) => `${tabId} ${name}`;

export function repeated(text: string, times: number, end: string): string {
	return text.repeat(times) + end;
}

export function selectionEnds(from: string, to: string): readonly string[] {
	return [from, to];
}

export function byName(a: string, b: string): number {
	return a.localeCompare(b);
}
