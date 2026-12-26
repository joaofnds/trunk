import type { FullFileCommands } from "../../../lib/diff/full-file-commands.js";

export class FakeFullFileCommands implements FullFileCommands {
	readonly commented: (readonly number[])[] = [];
	readonly stretched: (readonly number[])[] = [];

	comment(lines: ReadonlySet<number>): void {
		this.commented.push(inFileOrder(lines));
	}

	stretchComment(lines: ReadonlySet<number>): void {
		this.stretched.push(inFileOrder(lines));
	}

	linesHistory(): null {
		return null;
	}
}

function inFileOrder(lines: ReadonlySet<number>): readonly number[] {
	return Array.from(lines).sort((a, b) => a - b);
}
