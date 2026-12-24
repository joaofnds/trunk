interface Log {
	readonly type: string;
	readonly lines: readonly string[];
}

export async function read(log: Log, next: () => Promise<Log>) {
	const { type } = log;
	const { lines: shown } = log;
	const { type: nextType } = await next();
	const [first] = log.lines;

	return [type, shown, nextType, first];
}
