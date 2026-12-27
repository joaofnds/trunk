export interface Finder {
	readonly text: string;
	readonly index: number;
	readonly total: number;
	readonly searching: boolean;
	lookFor(text: string): void;
	step(by: 1 | -1): void;
}
