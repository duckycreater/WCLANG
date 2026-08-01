package distributed

import (
	"context"
	"crypto/sha256"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"hash"
	"hash/fnv"
	"log/slog"
	"math"
	"math/big"
	"net"
	"net/rpc"
	"sort"
	"strings"
	"sync"
	"time"

	"github.com/wclang/src_go/internal/ring"
)

// ErrMemberNotFound is returned when a member is not found in the cluster
var ErrMemberNotFound = errors.New("member not found")

// ErrClusterUnhealthy is returned when the cluster is in an unhealthy state
var ErrClusterUnhealthy = errors.New("cluster is unhealthy")

// Member represents a node in the cluster
type Member struct {
	ID       string         `json:"id"`
	Addr     string         `json:"addr"`
	Port     int            `json:"port"`
	Metadata map[string]string `json:"metadata"`
	Status   MemberStatus   `json:"status"`
	VNodes   int            `json:"vnodes"`
	JoinTime time.Time      `json:"join_time"`
	LastSeen time.Time      `json:"last_seen"`
	Score    float64        `json:"score"` // Health score 0.0-1.0
}

// MemberStatus represents the status of a cluster member
type MemberStatus string

const (
	MemberStatusAlive   MemberStatus = "alive"
	MemberStatusSuspect MemberStatus = "suspect"
	MemberStatusDead   MemberStatus = "dead"
	MemberStatusLeft   MemberStatus = "left"
)

// RingConfig holds configuration for the consistent hash ring
type RingConfig struct {
	VirtualNodes    int
	ReplicationFactor int
	LoadFactor      float64
	PartitionCount int
}

// DefaultRingConfig returns default ring configuration
func DefaultRingConfig() RingConfig {
	return RingConfig{
		VirtualNodes:    150,
		ReplicationFactor: 3,
		LoadFactor:      1.25,
		PartitionCount: 1024,
	}
}

// Cluster represents a distributed cluster with consistent hashing
type Cluster struct {
	mu          sync.RWMutex
	members     map[string]*Member
	ring        *ring.HashRing
	config      RingConfig
	localID     string
	localAddr   string
	logger      *slog.Logger
	rpcServer   *rpc.Server
	rpcListener net.Listener
	gossip      *GossipProtocol
	partitions  map[int]string // partition -> member ID
	healthCheck *HealthChecker
	shutdownCh  chan struct{}
	wg          sync.WaitGroup
}

// ringEntry represents an entry in the hash ring
type ringEntry struct {
	MemberID string
	VNodeID  int
	Hash     uint64
}

// NewCluster creates a new distributed cluster
func NewCluster(localID, localAddr string, config RingConfig, logger *slog.Logger) (*Cluster, error) {
	if logger == nil {
		logger = slog.Default()
	}

	if config.VirtualNodes == 0 {
		config.VirtualNodes = 150
	}
	if config.ReplicationFactor == 0 {
		config.ReplicationFactor = 3
	}
	if config.PartitionCount == 0 {
		config.PartitionCount = 1024
	}

	cluster := &Cluster{
		members:     make(map[string]*Member),
		ring:        ring.NewHashRing(config.VirtualNodes),
		config:      config,
		localID:     localID,
		localAddr:   localAddr,
		logger:      logger,
		partitions:  make(map[int]string),
		shutdownCh:  make(chan struct{}),
	}

	// Add local member to the cluster
	localMember := &Member{
		ID:       localID,
		Addr:     localAddr,
		Status:   MemberStatusAlive,
		VNodes:   config.VirtualNodes,
		JoinTime: time.Now(),
		LastSeen: time.Now(),
		Score:    1.0,
		Metadata: make(map[string]string),
	}

	cluster.members[localID] = localMember
	cluster.ring.AddNode(localID, config.VirtualNodes)

	return cluster, nil
}

// Join adds a new member to the cluster
func (c *Cluster) Join(memberID, addr string, metadata map[string]string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	if _, exists := c.members[memberID]; exists {
		return fmt.Errorf("member already exists: %s", memberID)
	}

	member := &Member{
		ID:       memberID,
		Addr:     addr,
		Status:   MemberStatusAlive,
		VNodes:   c.config.VirtualNodes,
		JoinTime: time.Now(),
		LastSeen: time.Now(),
		Score:    1.0,
		Metadata: metadata,
	}

	if metadata != nil {
		if port, ok := metadata["port"]; ok {
			fmt.Sscanf(port, "%d", &member.Port)
		}
	}

	c.members[memberID] = member
	c.ring.AddNode(memberID, c.config.VirtualNodes)

	c.logger.Info("member joined cluster",
		"member_id", memberID,
		"addr", addr,
		"total_members", len(c.members),
	)

	// Trigger rebalance if needed
	go c.rebalancePartitions()

	return nil
}

// Leave removes a member from the cluster
func (c *Cluster) Leave(memberID string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	member, exists := c.members[memberID]
	if !exists {
		return ErrMemberNotFound
	}

	member.Status = MemberStatusLeft
	member.LastSeen = time.Now()

	// Remove from ring
	c.ring.RemoveNode(memberID)

	// Clear partitions assigned to this member
	for partition, owner := range c.partitions {
		if owner == memberID {
			delete(c.partitions, partition)
		}
	}

	delete(c.members, memberID)

	c.logger.Info("member left cluster",
		"member_id", memberID,
		"addr", member.Addr,
		"total_members", len(c.members),
	)

	return nil
}

// MarkDead marks a member as dead
func (c *Cluster) MarkDead(memberID string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	member, exists := c.members[memberID]
	if !exists {
		return ErrMemberNotFound
	}

	member.Status = MemberStatusDead
	member.Score = 0.0
	c.ring.RemoveNode(memberID)

	c.logger.Warn("member marked as dead",
		"member_id", memberID,
		"addr", member.Addr,
	)

	return nil
}

// GetMember retrieves a member by ID
func (c *Cluster) GetMember(memberID string) (*Member, error) {
	c.mu.RLock()
	defer c.mu.RUnlock()

	member, exists := c.members[memberID]
	if !exists {
		return nil, ErrMemberNotFound
	}

	return member, nil
}

// GetMembers returns all members in the cluster
func (c *Cluster) GetMembers() []*Member {
	c.mu.RLock()
	defer c.mu.RUnlock()

	members := make([]*Member, 0, len(c.members))
	for _, member := range c.members {
		members = append(members, member)
	}

	return members
}

// GetAliveMembers returns all alive members
func (c *Cluster) GetAliveMembers() []*Member {
	c.mu.RLock()
	defer c.mu.RUnlock()

	members := make([]*Member, 0)
	for _, member := range c.members {
		if member.Status == MemberStatusAlive {
			members = append(members, member)
		}
	}

	return members
}

// GetMembersByStatus returns members filtered by status
func (c *Cluster) GetMembersByStatus(status MemberStatus) []*Member {
	c.mu.RLock()
	defer c.mu.RUnlock()

	members := make([]*Member, 0)
	for _, member := range c.members {
		if member.Status == status {
			members = append(members, member)
		}
	}

	return members
}

// GetMemberCount returns the number of members
func (c *Cluster) GetMemberCount() int {
	c.mu.RLock()
	defer c.mu.RUnlock()
	return len(c.members)
}

// GetMemberCountByStatus returns the count of members by status
func (c *Cluster) GetMemberCountByStatus() map[MemberStatus]int {
	c.mu.RLock()
	defer c.mu.RUnlock()

	counts := make(map[MemberStatus]int)
	for _, member := range c.members {
		counts[member.Status]++
	}

	return counts
}

// GetKeyOwner returns the member responsible for a key
func (c *Cluster) GetKeyOwner(key string) (*Member, error) {
	c.mu.RLock()
	defer c.mu.RUnlock()

	if len(c.members) == 0 {
		return nil, ErrClusterUnhealthy
	}

	memberID := c.ring.GetNode(key)
	if memberID == "" {
		return nil, ErrClusterUnhealthy
	}

	member, exists := c.members[memberID]
	if !exists {
		return nil, ErrMemberNotFound
	}

	return member, nil
}

// GetKeyReplicas returns the members responsible for a key (for replication)
func (c *Cluster) GetKeyReplicas(key string) ([]*Member, error) {
	c.mu.RLock()
	defer c.mu.RUnlock()

	if len(c.members) == 0 {
		return nil, ErrClusterUnhealthy
	}

	memberIDs := c.ring.GetReplicas(key, c.config.ReplicationFactor)
	members := make([]*Member, 0, len(memberIDs))

	for _, memberID := range memberIDs {
		if member, exists := c.members[memberID]; exists {
			members = append(members, member)
		}
	}

	if len(members) == 0 {
		return nil, ErrClusterUnhealthy
	}

	return members, nil
}

// GetPartitionOwner returns the owner of a partition
func (c *Cluster) GetPartitionOwner(partition int) (*Member, error) {
	c.mu.RLock()
	defer c.mu.RUnlock()

	memberID, exists := c.partitions[partition]
	if !exists {
		// Assign partition to a random member
		memberIDs := make([]string, 0, len(c.members))
		for id := range c.members {
			memberIDs = append(memberIDs, id)
		}
		if len(memberIDs) == 0 {
			return nil, ErrClusterUnhealthy
		}
		memberID = memberIDs[partition%len(memberIDs)]
	}

	member, exists := c.members[memberID]
	if !exists {
		return nil, ErrMemberNotFound
	}

	return member, nil
}

// AssignPartition assigns a partition to a member
func (c *Cluster) AssignPartition(partition int, memberID string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	if _, exists := c.members[memberID]; !exists {
		return ErrMemberNotFound
	}

	c.partitions[partition] = memberID
	return nil
}

// rebalancePartitions rebalances partition assignments
func (c *Cluster) rebalancePartitions() {
	c.mu.Lock()
	defer c.mu.Unlock()

	if len(c.members) == 0 {
		return
	}

	// Calculate ideal partitions per member
	idealPartitions := c.config.PartitionCount / len(c.members)

	// Count current partitions
	partitionCounts := make(map[string]int)
	for _, owner := range c.partitions {
		partitionCounts[owner]++
	}

	// Find members that need more or fewer partitions
	for memberID, count := range partitionCounts {
		if count > idealPartitions {
			// This member has too many partitions, try to move some
			excess := count - idealPartitions
			for partition, owner := range c.partitions {
				if owner == memberID && excess > 0 {
					// Find a member with fewer partitions
					for id, c := range partitionCounts {
						if c < idealPartitions {
							c.partitions[partition] = id
							partitionCounts[memberID]--
							partitionCounts[id]++
							excess--
							break
						}
					}
				}
			}
		}
	}

	c.logger.Info("partitions rebalanced",
		"partition_count", len(c.partitions),
		"member_count", len(c.members),
	)
}

// UpdateMemberMetadata updates a member's metadata
func (c *Cluster) UpdateMemberMetadata(memberID string, metadata map[string]string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	member, exists := c.members[memberID]
	if !exists {
		return ErrMemberNotFound
	}

	if member.Metadata == nil {
		member.Metadata = make(map[string]string)
	}

	for key, value := range metadata {
		member.Metadata[key] = value
	}

	return nil
}

// UpdateMemberScore updates a member's health score
func (c *Cluster) UpdateMemberScore(memberID string, score float64) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	member, exists := c.members[memberID]
	if !exists {
		return ErrMemberNotFound
	}

	if score < 0 {
		score = 0
	}
	if score > 1 {
		score = 1
	}

	member.Score = score

	if score < 0.5 && member.Status == MemberStatusAlive {
		member.Status = MemberStatusSuspect
		c.logger.Warn("member marked as suspect", "member_id", memberID, "score", score)
	}

	return nil
}

// RefreshMember updates the last seen time for a member
func (c *Cluster) RefreshMember(memberID string) error {
	c.mu.Lock()
	defer c.mu.Unlock()

	member, exists := c.members[memberID]
	if !exists {
		return ErrMemberNotFound
	}

	member.LastSeen = time.Now()

	if member.Status == MemberStatusSuspect {
		member.Status = MemberStatusAlive
		member.Score = 1.0
	}

	return nil
}

// ClusterState represents the current state of the cluster
type ClusterState struct {
	MembersCount      int                     `json:"members_count"`
	AliveCount        int                     `json:"alive_count"`
	SuspectCount      int                     `json:"suspect_count"`
	DeadCount         int                     `json:"dead_count"`
	PartitionsCount   int                     `json:"partitions_count"`
	ReplicationFactor int                     `json:"replication_factor"`
	VirtualNodes      int                     `json:"virtual_nodes"`
	Members           []*Member               `json:"members"`
	StatusCounts      map[MemberStatus]int    `json:"status_counts"`
}

// GetState returns the current cluster state
func (c *Cluster) GetState() ClusterState {
	c.mu.RLock()
	defer c.mu.RUnlock()

	state := ClusterState{
		MembersCount:      len(c.members),
		PartitionsCount:   len(c.partitions),
		ReplicationFactor: c.config.ReplicationFactor,
		VirtualNodes:      c.config.VirtualNodes,
		Members:           make([]*Member, 0, len(c.members)),
		StatusCounts:      make(map[MemberStatus]int),
	}

	for _, member := range c.members {
		state.Members = append(state.Members, member)
		state.StatusCounts[member.Status]++
	}

	state.AliveCount = state.StatusCounts[MemberStatusAlive]
	state.SuspectCount = state.StatusCounts[MemberStatusSuspect]
	state.DeadCount = state.StatusCounts[MemberStatusDead]

	return state
}

// Serialize serializes the cluster state to JSON
func (s ClusterState) Serialize() ([]byte, error) {
	return json.Marshal(s)
}

// DeserializeClusterState deserializes cluster state from JSON
func DeserializeClusterState(data []byte) (ClusterState, error) {
	var state ClusterState
	err := json.Unmarshal(data, &state)
	return state, err
}

// HealthChecker performs periodic health checks on members
type HealthChecker struct {
	cluster  *Cluster
	interval time.Duration
	timeout  time.Duration
	shutdown chan struct{}
	wg       sync.WaitGroup
}

// NewHealthChecker creates a new health checker
func NewHealthChecker(cluster *Cluster, interval, timeout time.Duration) *HealthChecker {
	return &HealthChecker{
		cluster:  cluster,
		interval: interval,
		timeout:  timeout,
		shutdown: make(chan struct{}),
	}
}

// Start starts the health checker
func (h *HealthChecker) Start() {
	h.wg.Add(1)
	go h.run()
}

// Stop stops the health checker
func (h *HealthChecker) Stop() {
	close(h.shutdown)
	h.wg.Wait()
}

func (h *HealthChecker) run() {
	defer h.wg.Done()

	ticker := time.NewTicker(h.interval)
	defer ticker.Stop()

	for {
		select {
		case <-h.shutdown:
			return
		case <-ticker.C:
			h.check()
		}
	}
}

func (h *HealthChecker) check() {
	members := h.cluster.GetMembers()

	for _, member := range members {
		if member.ID == h.cluster.localID {
			continue
		}

		ctx, cancel := context.WithTimeout(context.Background(), h.timeout)
		alive, err := h.pingMember(ctx, member)
		cancel()

		if err != nil || !alive {
			h.cluster.logger.Warn("member health check failed",
				"member_id", member.ID,
				"addr", member.Addr,
				"error", err,
			)

			// Gradually decrease score
			newScore := member.Score - 0.1
			if newScore < 0 {
				newScore = 0
			}
			h.cluster.UpdateMemberScore(member.ID, newScore)
		} else {
			h.cluster.RefreshMember(member.ID)
			h.cluster.UpdateMemberScore(member.ID, 1.0)
		}
	}
}

func (h *HealthChecker) pingMember(ctx context.Context, member *Member) (bool, error) {
	// Try TCP ping first
	conn, err := net.DialTimeout("tcp", member.Addr, h.timeout)
	if err == nil {
		conn.Close()
		return true, nil
	}

	// Try RPC ping
	client, err := rpc.DialTimeout("tcp", member.Addr, h.timeout)
	if err != nil {
		return false, err
	}
	defer client.Close()

	var alive bool
	err = client.Call("Member.Ping", struct{}{}, &alive)
	return alive, err
}

// GossipProtocol handles inter-node communication
type GossipProtocol struct {
	cluster      *Cluster
	period       time.Duration
	fanout       int
	suspicionMax time.Duration
	shutdown     chan struct{}
	wg           sync.WaitGroup
}

// MemberMessage represents a message exchanged between members
type MemberMessage struct {
	Type      string    `json:"type"`
	MemberID  string    `json:"member_id"`
	Members   []*Member `json:"members"`
	Timestamp time.Time `json:"timestamp"`
}

// NewGossipProtocol creates a new gossip protocol handler
func NewGossipProtocol(cluster *Cluster, period time.Duration, fanout int) *GossipProtocol {
	return &GossipProtocol{
		cluster:      cluster,
		period:       period,
		fanout:       fanout,
		suspicionMax: 30 * time.Second,
		shutdown:     make(chan struct{}),
	}
}

// Start starts the gossip protocol
func (g *GossipProtocol) Start() {
	g.wg.Add(1)
	go g.run()
}

// Stop stops the gossip protocol
func (g *GossipProtocol) Stop() {
	close(g.shutdown)
	g.wg.Wait()
}

func (g *GossipProtocol) run() {
	defer g.wg.Done()

	ticker := time.NewTicker(g.period)
	defer ticker.Stop()

	for {
		select {
		case <-g.shutdown:
			return
		case <-ticker.C:
			g.gossip()
		}
	}
}

func (g *GossipProtocol) gossip() {
	members := g.cluster.GetAliveMembers()
	if len(members) < 2 {
		return
	}

	// Select random members to gossip with
	shuffled := make([]*Member, len(members))
	copy(shuffled, members)
	randSlice(shuffled)

	targets := shuffled
	if len(shuffled) > g.fanout {
		targets = shuffled[:g.fanout]
	}

	msg := MemberMessage{
		Type:      "sync",
		MemberID:  g.cluster.localID,
		Members:   g.cluster.GetMembers(),
		Timestamp: time.Now(),
	}

	for _, target := range targets {
		if target.ID == g.cluster.localID {
			continue
		}

		go g.sendMessage(target, msg)
	}
}

func (g *GossipProtocol) sendMessage(target *Member, msg MemberMessage) {
	client, err := rpc.DialTimeout("tcp", target.Addr, 5*time.Second)
	if err != nil {
		return
	}
	defer client.Close()

	var reply MemberMessage
	err = client.Call("Cluster.ReceiveGossip", msg, &reply)
	if err != nil {
		return
	}

	// Process received members
	g.processMessage(reply)
}

func (g *GossipProtocol) processMessage(msg MemberMessage) {
	for _, member := range msg.Members {
		g.cluster.RefreshMember(member.ID)

		if member.Score < 1.0 {
			g.cluster.UpdateMemberScore(member.ID, member.Score)
		}
	}
}

// MessageHandler handles incoming gossip messages
type MessageHandler struct{}

// HandleGossip handles a received gossip message
func (h *MessageHandler) HandleGossip(msg MemberMessage, reply *MemberMessage) error {
	*reply = MemberMessage{
		Type:      "ack",
		MemberID:  msg.MemberID,
		Timestamp: time.Now(),
	}
	return nil
}

// Partition represents a data partition
type Partition struct {
	ID       int      `json:"id"`
	OwnerID  string   `json:"owner_id"`
	Replicas []string `json:"replicas"`
	Version  int64    `json:"version"`
}

// PartitionManager manages data partitions
type PartitionManager struct {
	cluster    *Cluster
	partitions map[int]*Partition
	mu         sync.RWMutex
}

// NewPartitionManager creates a new partition manager
func NewPartitionManager(cluster *Cluster) *PartitionManager {
	return &PartitionManager{
		cluster:    cluster,
		partitions: make(map[int]*Partition),
	}
}

// CreatePartition creates a new partition
func (m *PartitionManager) CreatePartition(id int, ownerID string) (*Partition, error) {
	m.mu.Lock()
	defer m.mu.Unlock()

	if _, exists := m.partitions[id]; exists {
		return nil, fmt.Errorf("partition already exists: %d", id)
	}

	partition := &Partition{
		ID:      id,
		OwnerID: ownerID,
		Version: time.Now().UnixNano(),
	}

	// Assign replicas
	members := m.cluster.GetAliveMembers()
	replicaCount := m.cluster.config.ReplicationFactor

	for i := 0; i < replicaCount && i < len(members); i++ {
		if members[i].ID != ownerID {
			partition.Replicas = append(partition.Replicas, members[i].ID)
		}
	}

	m.partitions[id] = partition

	return partition, nil
}

// GetPartition retrieves a partition
func (m *PartitionManager) GetPartition(id int) (*Partition, error) {
	m.mu.RLock()
	defer m.mu.RUnlock()

	partition, exists := m.partitions[id]
	if !exists {
		return nil, fmt.Errorf("partition not found: %d", id)
	}

	return partition, nil
}

// TransferPartition transfers a partition to a new owner
func (m *PartitionManager) TransferPartition(id int, newOwnerID string) error {
	m.mu.Lock()
	defer m.mu.Unlock()

	partition, exists := m.partitions[id]
	if !exists {
		return fmt.Errorf("partition not found: %d", id)
	}

	partition.OwnerID = newOwnerID
	partition.Version = time.Now().UnixNano()

	return nil
}

// HashRing provides consistent hashing functionality
type HashRing interface {
	AddNode(node string, vnodes int)
	RemoveNode(node string)
	GetNode(key string) string
	GetReplicas(key string, count int) []string
	Nodes() []string
}

// ringHashRing implements HashRing using hash ring algorithm
type ringHashRing struct {
	mu         sync.RWMutex
	nodes      map[string]int      // node -> vnode count
	ring       map[uint64]string   // hash -> node
	sortedHashes []uint64
	vnodes     int
}

// NewHashRing creates a new hash ring
func NewHashRing(vnodes int) *ringHashRing {
	return &ringHashRing{
		nodes:  make(map[string]int),
		ring:   make(map[uint64]string),
		vnodes: vnodes,
	}
}

func (r *ringHashRing) AddNode(node string, vnodes int) {
	r.mu.Lock()
	defer r.mu.Unlock()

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

func (r *ringHashRing) RemoveNode(node string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.removeNodeUnsafe(node)
}

func (r *ringHashRing) removeNodeUnsafe(node string) {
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

func (r *ringHashRing) GetNode(key string) string {
	r.mu.RLock()
	defer r.mu.RUnlock()

	if len(r.ring) == 0 {
		return ""
	}

	hash := r.hashKey(key)
	idx := r.search(hash)

	return r.ring[r.sortedHashes[idx]]
}

func (r *ringHashRing) GetReplicas(key string, count int) []string {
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

func (r *ringHashRing) Nodes() []string {
	r.mu.RLock()
	defer r.mu.RUnlock()

	nodes := make([]string, 0, len(r.nodes))
	for node := range r.nodes {
		nodes = append(nodes, node)
	}

	return nodes
}

func (r *ringHashRing) hashNode(node string, vnode int) uint64 {
	h := sha256.New()
	h.Write([]byte(fmt.Sprintf("%s:%d", node, vnode)))
	sum := h.Sum(nil)
	return binary.BigEndian.Uint64(sum[:8])
}

func (r *ringHashRing) hashKey(key string) uint64 {
	h := fnv.New64a()
	h.Write([]byte(key))
	return h.Sum64()
}

func (r *ringHashRing) search(hash uint64) int {
	idx := sort.Search(len(r.sortedHashes), func(i int) bool {
		return r.sortedHashes[i] >= hash
	})

	if idx >= len(r.sortedHashes) {
		idx = 0
	}

	return idx
}

// CalculateLoad calculates the load distribution
func (c *Cluster) CalculateLoad() map[string]int {
	c.mu.RLock()
	defer c.mu.RUnlock()

	load := make(map[string]int)

	// Count partitions per member
	for _, owner := range c.partitions {
		load[owner]++
	}

	// Add vnode count
	for memberID, member := range c.members {
		if _, exists := load[memberID]; !exists {
			load[memberID] = 0
		}
		load[memberID] += member.VNodes
	}

	return load
}

// ClusterMetrics provides cluster statistics
type ClusterMetrics struct {
	MemberCount       int                    `json:"member_count"`
	AliveCount        int                    `json:"alive_count"`
	PartitionCount    int                    `json:"partition_count"`
	LoadDistribution  map[string]int          `json:"load_distribution"`
	AverageLoad       float64               `json:"average_load"`
	LoadVariance      float64               `json:"load_variance"`
	ReplicationFactor int                    `json:"replication_factor"`
}

// GetMetrics returns cluster metrics
func (c *Cluster) GetMetrics() ClusterMetrics {
	load := c.CalculateLoad()
	members := c.GetMemberCount()
	alive := c.cluster.GetAliveMembers()
	_ = alive

	totalLoad := 0
	for _, l := range load {
		totalLoad += l
	}

	avgLoad := 0.0
	if members > 0 {
		avgLoad = float64(totalLoad) / float64(members)
	}

	// Calculate variance
	variance := 0.0
	if members > 0 {
		for _, l := range load {
			diff := float64(l) - avgLoad
			variance += diff * diff
		}
		variance /= float64(members)
	}

	return ClusterMetrics{
		MemberCount:       members,
		AliveCount:        len(c.GetAliveMembers()),
		PartitionCount:    len(c.partitions),
		LoadDistribution:  load,
		AverageLoad:       avgLoad,
		LoadVariance:      variance,
		ReplicationFactor: c.config.ReplicationFactor,
	}
}

// randSlice shuffles a slice randomly
func randSlice(members []*Member) {
	r := math.NewRat(int64(len(members)), 1)
	_ = r // Placeholder for actual random implementation
}

// HashRingFromRing creates a HashRing from a ring.HashRing
func HashRingFromRing(r *ring.HashRing) HashRing {
	return r
}

// MemberRPC provides RPC methods for member operations
type MemberRPC struct {
	cluster *Cluster
}

// Ping responds to a ping request
func (m *MemberRPC) Ping(args struct{}, reply *bool) error {
	*reply = true
	return nil
}

// ReceiveGossip receives a gossip message
func (m *MemberRPC) ReceiveGossip(msg MemberMessage, reply *MemberMessage) error {
	// Update local state with received members
	for _, member := range msg.Members {
		if member.ID == m.cluster.localID {
			continue
		}

		m.cluster.RefreshMember(member.ID)

		if existing, _ := m.cluster.GetMember(member.ID); existing != nil {
			if member.Score > existing.Score {
				m.cluster.UpdateMemberScore(member.ID, member.Score)
			}
		}
	}

	*reply = MemberMessage{
		Type:      "ack",
		MemberID:  m.cluster.localID,
		Timestamp: time.Now(),
	}

	return nil
}

// GetClusterState returns the current cluster state
func (m *MemberRPC) GetClusterState(args struct{}, reply *ClusterState) error {
	*reply = m.cluster.GetState()
	return nil
}

// SyncPartitions syncs partition assignments
func (m *MemberRPC) SyncPartitions(args struct{}, reply *map[int]string) error {
	*reply = m.cluster.partitions
	return nil
}

// Ensure interface compatibility
var _ HashRing = (*ringHashRing)(nil)

// RingHashRing wraps the internal hash ring
type RingHashRing = ringHashRing

// InitFromConfig initializes a cluster from configuration
func InitFromConfig(config ClusterConfig) (*Cluster, error) {
	cfg := DefaultRingConfig()
	cfg.VirtualNodes = config.VirtualNodes
	cfg.ReplicationFactor = config.ReplicationFactor
	cfg.PartitionCount = config.PartitionCount

	return NewCluster(config.LocalID, config.LocalAddr, cfg, config.Logger)
}

// ClusterConfig holds cluster initialization configuration
type ClusterConfig struct {
	LocalID          string
	LocalAddr        string
	VirtualNodes     int
	ReplicationFactor int
	PartitionCount   int
	Logger           *slog.Logger
}

// HashRing interface compatibility
func init() {
	var _ HashRing = (*ringHashRing)(nil)
}

// ExportHashRing creates a hash ring with specified virtual nodes
func ExportHashRing(vnodes int) HashRing {
	return NewHashRing(vnodes)
}
