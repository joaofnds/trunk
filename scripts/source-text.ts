const COMMENT = /<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<![:"'`\w])\/\/[^\n]*/g;

export function commentsIn(source: string): readonly string[] {
	return source.match(COMMENT) ?? [];
}

/** The source with every comment blanked in place, so a guard reads only what
 *  draws and each line keeps its number. */
export function withoutComments(source: string): string {
	return source.replace(COMMENT, blanked);
}

export function blanked(text: string): string {
	return text.replace(/[^\n]/g, " ");
}

export function lineAt(source: string, index: number): number {
	return source.slice(0, index).split("\n").length;
}
