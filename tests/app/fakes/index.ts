export interface TauriFake {
	readonly plugin: string;
	answer(command: string, args: Record<string, unknown>): unknown;
	reset(): void;
}

export class UnknownFakeCommand extends Error {
	constructor(plugin: string, command: string) {
		super(`the ${plugin} fake has no answer for ${command}`);
	}
}
