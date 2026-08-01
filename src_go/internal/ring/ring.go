package ring

import (
	"crypto/sha256"
	"encoding/binary"
	"fmt"
	"hash/fnv"
	"sort"
	"sync"
)

// HashRing provides consistent hashing functionality
type HashRing struct {
	mu           sync.RWMutex
	nodes        map[string]int      // node -> vnode count
	ring         map[uint64]string   // hash -> node
	sortedHashes []uint64
	vnodes       int
}

// NewHashRing creates a new hash ring
func NewHashRing(vnodes int) *HashRing {
	if vnodes <= 0 {
		vnodes = 150
	}
	return &HashRing{
		nodes:  make(map[string]int),
		ring:   make(map[uint64]string),
		vnodes: vnodes,
	}
}

// AddNode adds a node to the hash ring
func (r *HashRing) AddNode(node string, vnodes int) {
	r.mu.Lock()
	defer r.mu.Unlock()

	if vnodes <= 0 {
		vnodes = r.vnodes
	}

	// Remove existing node first
	r.removeNodeUnsafe(node)

	r.nodes[node] = vnodes

	for i := 0; i < vnodes; i++ {
		hash := r.hashNode(node, i)
		r.ring[hash] = node
		r.sortedHashes = append(r.sortedHashes, hash)
	}

	sort.Slice(r.sortedHashes, func(i, j int) bool {
		return r.sortedHashes[i] < r.sortedHashes[j]
	})
}

// RemoveNode removes a node from the hash ring
func (r *HashRing) RemoveNode(node string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.removeNodeUnsafe(node)
}

func (r *HashRing) removeNodeUnsafe(node string) {
	vnodes, exists := r.nodes[node]
	if !exists {
		return
	}

	for i := 0; i < vnodes; i++ {
		hash := r.hashNode(node, i)
		delete(r.ring, hash)

		idx := sort.Search(len(r.sortedHashes), func(i int) bool {
			return r.sortedHashes[i] >= hash
		})
		if idx < len(r.sortedHashes) && r.sortedHashes[idx] == hash {
			r.sortedHashes = append(r.sortedHashes[:idx], r.sortedHashes[idx+1:]...)
		}
	}

	delete(r.nodes, node)
}

// GetNode gets the node responsible for a key
func (r *HashRing) GetNode(key string) string {
	r.mu.RLock()
	defer r.mu.RUnlock()

	if len(r.ring) == 0 {
		return ""
	}

	hash := r.hashKey(key)
	idx := r.search(hash)

	return r.ring[r.sortedHashes[idx]]
}

// GetReplicas gets the replica nodes for a key
func (r *HashRing) GetReplicas(key string, count int) []string {
	r.mu.RLock()
	defer r.mu.RUnlock()

	if len(r.ring) == 0 {
		return nil
	}

	replicas := make([]string, 0, count)
	seen := make(map[string]bool)

	hash := r.hashKey(key)
	idx := r.search(hash)

	for i := 0; i < len(r.sortedHashes) && len(replicas) < count; i++ {
		ringIdx := (idx + i) % len(r.sortedHashes)
		node := r.ring[r.sortedHashes[ringIdx]]

		if !seen[node] {
			replicas = append(replicas, node)
			seen[node] = true
		}
	}

	return replicas
}

// Nodes returns all nodes in the ring
func (r *HashRing) Nodes() []string {
	r.mu.RLock()
	defer r.mu.RUnlock()

	nodes := make([]string, 0, len(r.nodes))
	for node := range r.nodes {
		nodes = append(nodes, node)
	}

	return nodes
}

// NodeCount returns the number of nodes
func (r *HashRing) NodeCount() int {
	r.mu.RLock()
	defer r.mu.RUnlock()
	return len(r.nodes)
}

// VNodeCount returns the total vnode count
func (r *HashRing) VNodeCount() int {
	r.mu.RLock()
	defer r.mu.RUnlock()

	count := 0
	for _, vnodes := range r.nodes {
		count += vnodes
	}
	return count
}

// hashNode generates a hash for a node and vnode
func (r *HashRing) hashNode(node string, vnode int) uint64 {
	h := sha256.New()
	h.Write([]byte(fmt.Sprintf("%s:%d", node, vnode)))
	sum := h.Sum(nil)
	return binary.BigEndian.Uint64(sum[:8])
}

// hashKey generates a hash for a key
func (r *HashRing) hashKey(key string) uint64 {
	h := fnv.New64a()
	h.Write([]byte(key))
	return h.Sum64()
}

// search finds the index of the smallest hash >= key hash
func (r *HashRing) search(hash uint64) int {
	idx := sort.Search(len(r.sortedHashes), func(i int) bool {
		return r.sortedHashes[i] >= hash
	})

	if idx >= len(r.sortedHashes) {
		idx = 0
	}

	return idx
}

// Clear removes all nodes from the ring
func (r *HashRing) Clear() {
	r.mu.Lock()
	defer r.mu.Unlock()

	r.nodes = make(map[string]int)
	r.ring = make(map[uint64]string)
	r.sortedHashes = r.sortedHashes[:0]
}
