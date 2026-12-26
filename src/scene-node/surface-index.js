import { Box3, Vector3 } from "three";
import { MAX_DEPTH_RANK } from "../coplanar-depth.js";

// A median split keeps large walls in the same index as tiny details.
// Only a change to the set of meshes needs a new tree. Animation refits
// the ancestors of the moved boxes, leaving unrelated contacts intact.
function build(rows) {
	if (rows.length === 1) return rows[0];
	const box = new Box3();
	for (const row of rows) box.union(row.box);
	const { x, y, z } = box.getSize(new Vector3());
	const axis = x >= y && x >= z ? "x" : y >= z ? "y" : "z";
	rows.sort((a, b) => (a.box.min[axis] + a.box.max[axis]) - (b.box.min[axis] + b.box.max[axis]));
	const mid = rows.length >> 1;
	const left = build(rows.slice(0, mid)), right = build(rows.slice(mid));
	const branch = { left, right, box };
	left.parent = right.parent = branch;
	return branch;
}

function refit(branch) {
	if (!branch.dirty) return branch.box;
	branch.dirty = false;
	return branch.box.copy(refit(branch.left)).union(refit(branch.right));
}

export function surfaceIndex(coincident, lift) {
	let root, ordered = [], rerank = false;
	const moved = new Set();
	function unlink(item) {
		if (!item.peers?.size) return;
		for (const peer of item.peers) peer.peers.delete(item);
		item.peers.clear();
		rerank = true;
	}
	function link(item, other) {
		if (!item.box.intersectsBox(other.box)) return;
		if (other.left) {
			link(item, other.left);
			link(item, other.right);
			return;
		}
		if (item === other || (other.node.id > item.node.id && moved.has(other)) || !coincident(item, other)) return;
		(item.peers ??= new Set()).add(other);
		(other.peers ??= new Set()).add(item);
		rerank = true;
	}
	function sync(entries) {
		if (!root || ordered.length !== entries.size) {
			ordered = [...entries.values()].sort((a, b) => a.node.id - b.node.id);
			root = ordered.length ? build(ordered.slice()) : null;
			if (root) root.parent = null;
		} else {
			for (const item of moved) {
				for (let branch = item.parent; branch && !branch.dirty; branch = branch.parent) branch.dirty = true;
			}
			refit(root);
		}
		for (const item of moved) unlink(item);
		for (const item of moved) link(item, root);
		moved.clear();
		if (!rerank) return;
		// Creation order, independent of visible order and camera sort.
		for (const item of ordered) {
			if (!item.peers) continue;
			let rank = 0;
			for (const peer of item.peers) if (peer.node.id < item.node.id) rank = Math.max(rank, peer.rank + 1);
			rank = Math.min(MAX_DEPTH_RANK, rank);
			if (item.rank === rank) continue;
			item.bias?.restore();
			item.rank = rank;
			item.bias = rank ? lift(item.node, rank) : null;
		}
		rerank = false;
	}
	return {
		move(item) { moved.add(item); },
		remove(item) {
			item.bias?.restore();
			unlink(item);
			root = null;
		},
		sync,
	};
}
