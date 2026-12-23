const COMMENT = /<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<![:"'`\w])\/\/[^\n]*/g;

/** The source with every comment blanked in place, so a guard reads only what
 *  draws and each line keeps its number. */
export const withoutComments = (source: string) =>
	source.replace(COMMENT, (comment) => comment.replace(/[^\n]/g, " "));

export const lineAt = (source: string, index: number) =>
	source.slice(0, index).split("\n").length;
