interface Log {
	readonly type: string;
	readonly lines: readonly string[];
}

export function read(log: Log, { type }: Log, logs: ReadonlyMap<string, Log>) {
	const { type: kind, lines } = log;
	const { ...copy } = log;
	const [first, second] = lines;
	for (const [name] of logs) lines.includes(name);

	return [type, kind, copy, first, second, log.lines[0]];
}
