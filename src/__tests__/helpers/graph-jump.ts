interface JumpingGraph {
	scrollToOid(oid: string, isStillRequested: () => boolean): Promise<void>;
}

/** Has the graph go to a commit nobody turns away from meanwhile. */
export function jumpTo(graph: JumpingGraph, oid: string): Promise<void> {
	return graph.scrollToOid(oid, () => true);
}
