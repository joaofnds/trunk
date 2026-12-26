interface JumpingGraph {
	scrollToOid(oid: string, isStillRequested: () => boolean): Promise<void>;
}

export function jumpTo(graph: JumpingGraph, oid: string): Promise<void> {
	return graph.scrollToOid(oid, () => true);
}
