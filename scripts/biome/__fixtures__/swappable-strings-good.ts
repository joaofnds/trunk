interface NamedTab {
	readonly tabId: string;
	readonly name: string;
}

export const rename = ({ tabId, name }: NamedTab) => `${tabId} ${name}`;

export function repeated(text: string, times: number, end: string): string {
	return text.repeat(times) + end;
}

export function byName(one: string, other: string): number {
	return one.localeCompare(other);
}
