package distributed

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"math/rand"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

var (
	// ErrActorNotFound is returned when an actor is not found
	ErrActorNotFound = errors.New("actor not found")

	// ErrActorAlreadyExists is returned when trying to create an actor that already exists
	ErrActorAlreadyExists = errors.New("actor already exists")

	// ErrActorStopped is returned when sending to a stopped actor
	ErrActorStopped = errors.New("actor has stopped")

	// ErrInvalidMessage is returned for invalid messages
	ErrInvalidMessage = errors.New("invalid message")

	// ErrTimeout is returned when operation times out
	ErrTimeout = errors.New("operation timed out")

	// ErrSystemShutdown is returned when the actor system is shutting down
	ErrSystemShutdown = errors.New("actor system shutdown")
)

// PID is a process identifier for actors
type PID struct {
	ID   string `json:"id"`
	Addr string `json:"addr"`
}

// String returns a string representation of the PID
func (p PID) String() string {
	return fmt.Sprintf("%s@%s", p.ID, p.Addr)
}

// ActorRef is a reference to an actor
type ActorRef struct {
	PID    PID
	System *ActorSystem
}

// Send sends a message to the actor
func (r ActorRef) Send(ctx context.Context, msg interface{}) error {
	return r.System.Send(ctx, r.PID, msg)
}

// SendWithReply sends a message and waits for a reply
func (r ActorRef) SendWithReply(ctx context.Context, msg interface{}) (interface{}, error) {
	return r.System.SendWithReply(ctx, r.PID, msg)
}

// Actor represents an actor in the system
type Actor interface {
	// Receive is called when a message is received
	Receive(ctx context.Context, msg interface{})

	// PreStart is called before the actor starts
	PreStart(ctx context.Context) error

	// PostStop is called after the actor stops
	PostStop()
}

// ActorContext provides context for actor operations
type ActorContext struct {
	Sender   *PID
	Self     *PID
	Message  interface{}
	Children map[string]*PID
}

// ActorBase provides a base implementation for actors
type ActorBase struct {
	children    map[string]*PID
	supervisor  *PID
	mailboxSize int
}

// NewActorBase creates a new actor base
func NewActorBase() *ActorBase {
	return &ActorBase{
		children: make(map[string]*PID),
	}
}

// RegisterChild registers a child actor
func (a *ActorBase) RegisterChild(ctx *ActorContext, name string, pid *PID) {
	a.children[name] = pid
}

// GetChild returns a child actor by name
func (a *ActorBase) GetChild(name string) (*PID, bool) {
	pid, ok := a.children[name]
	return pid, ok
}

// Children returns all child PIDs
func (a *ActorBase) Children() map[string]*PID {
	return a.children
}

// SupervisorStrategy defines how a supervisor handles child failures
type SupervisorStrategy interface {
	HandleFailure(actor *PID, reason interface{})
}

// OneForOneStrategy restarts only the failed child
type OneForOneStrategy struct {
	MaxRetries int
	WithinTime time.Duration
	retries    map[string]int
	lastRetry  map[string]time.Time
	mu         sync.Mutex
}

// NewOneForOneStrategy creates a new one-for-one strategy
func NewOneForOneStrategy(maxRetries int, withinTime time.Duration) *OneForOneStrategy {
	return &OneForOneStrategy{
		MaxRetries: maxRetries,
		WithinTime: withinTime,
		retries:    make(map[string]int),
		lastRetry:  make(map[string]time.Time),
	}
}

func (s *OneForOneStrategy) HandleFailure(actor *PID, reason interface{}) {
	s.mu.Lock()
	defer s.mu.Unlock()

	now := time.Now()
	lastTime, exists := s.lastRetry[actor.ID]

	if exists && now.Sub(lastTime) > s.WithinTime {
		s.retries[actor.ID] = 0
	}

	s.retries[actor.ID]++
	s.lastRetry[actor.ID] = now

	if s.MaxRetries > 0 && s.retries[actor.ID] > s.MaxRetries {
		// Stop the actor
		return
	}

	// Restart would be handled here
}

// OneForAllStrategy restarts all children when one fails
type OneForAllStrategy struct {
	*OneForOneStrategy
}

// NewOneForAllStrategy creates a new one-for-all strategy
func NewOneForAllStrategy(maxRetries int, withinTime time.Duration) *OneForAllStrategy {
	return &OneForAllStrategy{
		OneForOneStrategy: NewOneForOneStrategy(maxRetries, withinTime),
	}
}

// RestForOneStrategy restarts the failed actor and all actors that were started after it
type RestForOneStrategy struct {
	*OneForOneStrategy
	order []string
}

// NewRestForOneStrategy creates a new rest-for-one strategy
func NewRestForOneStrategy(maxRetries int, withinTime time.Duration) *RestForOneStrategy {
	return &RestForOneStrategy{
		OneForOneStrategy: NewOneForOneStrategy(maxRetries, withinTime),
		order:             make([]string, 0),
	}
}

// SetOrder sets the restart order
func (s *RestForOneStrategy) SetOrder(order []string) {
	s.order = order
}

// ActorCell represents a running actor instance
type ActorCell struct {
	actor    Actor
	pid      PID
	mailbox  chan interface{}
	ref      ActorRef
	system   *ActorSystem
	context  ActorContext
	stopped  atomic.Bool
	stopCh   chan struct{}
	stopOnce sync.Once

	// Lifecycle
	preStartCalled atomic.Bool
	postStopCalled atomic.Bool
}

// newActorCell creates a new actor cell
func newActorCell(actor Actor, pid PID, system *ActorSystem, mailboxSize int) *ActorCell {
	if mailboxSize <= 0 {
		mailboxSize = 100
	}

	cell := &ActorCell{
		actor:   actor,
		pid:     pid,
		mailbox: make(chan interface{}, mailboxSize),
		ref: ActorRef{
			PID:    pid,
			System: system,
		},
		system: system,
		context: ActorContext{
			Sender:   nil,
			Self:     &pid,
			Children: make(map[string]*PID),
		},
		stopCh: make(chan struct{}),
	}

	return cell
}

// Start starts the actor
func (c *ActorCell) Start() {
	c.system.wg.Add(1)
	go c.run()
}

// run is the main actor loop
func (c *ActorCell) run() {
	defer c.handlePostStop()
	defer c.system.wg.Done()

	// Call PreStart if not already called
	if !c.preStartCalled.Load() {
		ctx := context.Background()
		if err := c.actor.PreStart(ctx); err != nil {
			c.system.logger.Error("actor preStart failed",
				"pid", c.pid.ID,
				"error", err,
			)
			return
		}
		c.preStartCalled.Store(true)
	}

	for {
		select {
		case msg := <-c.mailbox:
			if msg == nil {
				return
			}

			c.context.Message = msg
			c.safeReceive(msg)

		case <-c.stopCh:
			return
		}
	}
}

func (c *ActorCell) safeReceive(msg interface{}) {
	defer func() {
		if r := recover(); r != nil {
			c.system.logger.Error("actor panic",
				"pid", c.pid.ID,
				"panic", r,
			)
			c.system.handleFailure(c.pid, r)
		}
	}()

	c.actor.Receive(context.Background(), msg)
}

func (c *ActorCell) handlePostStop() {
	if c.postStopCalled.Load() {
		return
	}

	c.postStopCalled.Store(true)

	defer func() {
		if r := recover(); r != nil {
			c.system.logger.Error("actor postStop panic",
				"pid", c.pid.ID,
				"panic", r,
			)
		}
	}()

	c.actor.PostStop()
}

// Stop stops the actor
func (c *ActorCell) Stop() {
	c.stopOnce.Do(func() {
		c.stopped.Store(true)
		close(c.stopCh)
	})
}

// Send sends a message to the actor
func (c *ActorCell) Send(msg interface{}) error {
	if c.stopped.Load() {
		return ErrActorStopped
	}

	select {
	case c.mailbox <- msg:
		return nil
	default:
		// Mailbox full, block
		c.mailbox <- msg
		return nil
	}
}

// ActorSystem is the root actor system
type ActorSystem struct {
	mu       sync.RWMutex
	actors   map[string]*ActorCell
	name     string
	logger   *slog.Logger
	config   ActorSystemConfig
	registry *PIDRegistry
	deadLetter *ActorCell
	supervisor SupervisorStrategy
	wg       sync.WaitGroup
	stopped  atomic.Bool
	stopCh   chan struct{}
}

// ActorSystemConfig holds configuration for the actor system
type ActorSystemConfig struct {
	Name             string
	MailboxSize      int
	DeadLetterSize   int
	DispatcherCount  int
	Serializer       MessageSerializer
	Logger           *slog.Logger
}

// DefaultActorSystemConfig returns default configuration
func DefaultActorSystemConfig() ActorSystemConfig {
	return ActorSystemConfig{
		Name:            "default",
		MailboxSize:     100,
		DeadLetterSize:  1000,
		DispatcherCount: runtime.NumCPU(),
		Serializer:      &JSONSerializer{},
		Logger:          slog.Default(),
	}
}

// NewActorSystem creates a new actor system
func NewActorSystem(config ActorSystemConfig) (*ActorSystem, error) {
	if config.Logger == nil {
		config.Logger = slog.Default()
	}

	system := &ActorSystem{
		actors:   make(map[string]*ActorCell),
		name:     config.Name,
		logger:   config.Logger,
		config:   config,
		registry: NewPIDRegistry(),
		stopCh:   make(chan struct{}),
	}

	// Create dead letter handler
	deadLetterActor := &DeadLetterActor{
		system: system,
	}
	deadLetterPID := PID{ID: "/deadletter", Addr: config.Name}
	system.deadLetter = newActorCell(deadLetterActor, deadLetterPID, system, config.DeadLetterSize)
	system.deadLetter.Start()

	// Set default supervisor strategy
	system.supervisor = NewOneForOneStrategy(10, time.Minute)

	return system, nil
}

// Spawn creates and starts a new actor
func (s *ActorSystem) Spawn(id string, actor Actor, config ...ActorOption) (*PID, error) {
	if s.stopped.Load() {
		return nil, ErrSystemShutdown
	}

	s.mu.Lock()
	defer s.mu.Unlock()

	if _, exists := s.actors[id]; exists {
		return nil, ErrActorAlreadyExists
	}

	pid := PID{
		ID:   id,
		Addr: s.name,
	}

	cell := newActorCell(actor, pid, s, s.config.MailboxSize)

	// Apply options
	for _, opt := range config {
		opt(cell)
	}

	s.actors[id] = cell
	s.registry.Register(pid, cell)

	cell.Start()

	s.logger.Info("actor spawned",
		"pid", pid.String(),
	)

	return &pid, nil
}

// SpawnPrefix creates and starts a new actor with a unique ID
func (s *ActorSystem) SpawnPrefix(prefix string, actor Actor, config ...ActorOption) (*PID, error) {
	id := fmt.Sprintf("%s-%d", prefix, rand.Int63())
	return s.Spawn(id, actor, config...)
}

// ActorOption is a function that configures an actor cell
type ActorOption func(*ActorCell)

// WithMailboxSize sets the mailbox size
func WithMailboxSize(size int) ActorOption {
	return func(c *ActorCell) {
		c.mailboxSize = size
	}
}

// WithSupervisor sets the supervisor PID
func WithSupervisor(pid *PID) ActorOption {
	return func(c *ActorCell) {
		c.context.Self = pid
	}
}

// Send sends a message to an actor
func (s *ActorSystem) Send(ctx context.Context, pid PID, msg interface{}) error {
	if s.stopped.Load() {
		return ErrSystemShutdown
	}

	cell := s.getCell(pid)
	if cell == nil {
		s.deadLetter.Send(DeadLetter{
			Sender:  nil,
			PID:     pid,
			Message: msg,
		})
		return ErrActorNotFound
	}

	return cell.Send(msg)
}

// SendWithReply sends a message and waits for a reply
func (s *ActorSystem) SendWithReply(ctx context.Context, pid PID, msg interface{}) (interface{}, error) {
	if s.stopped.Load() {
		return nil, ErrSystemShutdown
	}

	replyCh := make(chan interface{}, 1)
	errCh := make(chan error, 1)

	// Wrap message with reply channel
	wrapper := &ReplyWrapper{
		Message: msg,
		ReplyCh: replyCh,
		ErrCh:   errCh,
	}

	cell := s.getCell(pid)
	if cell == nil {
		return nil, ErrActorNotFound
	}

	if err := cell.Send(wrapper); err != nil {
		return nil, err
	}

	// Wait for reply or timeout
	select {
	case <-ctx.Done():
		return nil, ErrTimeout
	case reply := <-replyCh:
		return reply, nil
	case err := <-errCh:
		return nil, err
	}
}

// getCell returns the actor cell for a PID
func (s *ActorSystem) getCell(pid PID) *ActorCell {
	s.mu.RLock()
	defer s.mu.RUnlock()

	cell, ok := s.actors[pid.ID]
	if !ok {
		return nil
	}
	return cell
}

// Stop stops an actor
func (s *ActorSystem) Stop(pid PID) error {
	s.mu.Lock()
	defer s.mu.Unlock()

	cell, ok := s.actors[pid.ID]
	if !ok {
		return ErrActorNotFound
	}

	cell.Stop()
	delete(s.actors, pid.ID)
	s.registry.Unregister(pid)

	s.logger.Info("actor stopped",
		"pid", pid.String(),
	)

	return nil
}

// StopAll stops all actors
func (s *ActorSystem) StopAll() {
	s.mu.Lock()
	defer s.mu.Unlock()

	s.stopped.Store(true)
	close(s.stopCh)

	for id, cell := range s.actors {
		cell.Stop()
		delete(s.actors, id)
	}

	s.wg.Wait()
}

// handleFailure handles an actor failure
func (s *ActorSystem) handleFailure(pid PID, reason interface{}) {
	if s.supervisor != nil {
		s.supervisor.HandleFailure(&pid, reason)
	}
}

// GetActorRef returns an ActorRef for a PID
func (s *ActorSystem) GetActorRef(pid PID) ActorRef {
	return ActorRef{
		PID:    pid,
		System: s,
	}
}

// PIDRegistry manages PID to ActorCell mappings
type PIDRegistry struct {
	mu    sync.RWMutex
	pids  map[string]*ActorCell
}

// NewPIDRegistry creates a new PID registry
func NewPIDRegistry() *PIDRegistry {
	return &PIDRegistry{
		pids: make(map[string]*ActorCell),
	}
}

// Register registers a PID
func (r *PIDRegistry) Register(pid PID, cell *ActorCell) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.pids[pid.ID] = cell
}

// Unregister unregisters a PID
func (r *PIDRegistry) Unregister(pid PID) {
	r.mu.Lock()
	defer r.mu.Unlock()
	delete(r.pids, pid.ID)
}

// Get returns the cell for a PID
func (r *PIDRegistry) Get(pid PID) (*ActorCell, bool) {
	r.mu.RLock()
	defer r.mu.RUnlock()
	cell, ok := r.pids[pid.ID]
	return cell, ok
}

// DeadLetterActor handles dead letters
type DeadLetterActor struct {
	system *ActorSystem
}

func (a *DeadLetterActor) Receive(ctx context.Context, msg interface{}) {
	dl, ok := msg.(DeadLetter)
	if !ok {
		return
	}

	a.system.logger.Warn("dead letter received",
		"message_type", fmt.Sprintf("%T", dl.Message),
		"target_pid", dl.PID.String(),
	)
}

func (a *DeadLetterActor) PreStart(ctx context.Context) error {
	return nil
}

func (a *DeadLetterActor) PostStop() {}

// DeadLetter represents an undelivered message
type DeadLetter struct {
	Sender  *PID
	PID     PID
	Message interface{}
}

// ReplyWrapper wraps a message with reply channels
type ReplyWrapper struct {
	Message interface{}
	ReplyCh chan<- interface{}
	ErrCh   chan<- error
}

// MessageSerializer serializes/deserializes messages
type MessageSerializer interface {
	Serialize(msg interface{}) ([]byte, error)
	Deserialize(data []byte) (interface{}, error)
}

// JSONSerializer uses JSON for message serialization
type JSONSerializer struct{}

// Serialize serializes a message to JSON
func (s *JSONSerializer) Serialize(msg interface{}) ([]byte, error) {
	return nil, nil // Placeholder
}

// Deserialize deserializes a message from JSON
func (s *JSONSerializer) Deserialize(data []byte) (interface{}, error) {
	return nil, nil // Placeholder
}

// FSMActor provides a base for finite state machine actors
type FSMActor struct {
	ActorBase
	state     string
	states    map[string]StateReceiver
	stateData map[string]interface{}
	mu        sync.Mutex
}

// StateReceiver is called when entering a state
type StateReceiver func(ctx context.Context, state string, data interface{})

// NewFSMActor creates a new FSM actor
func NewFSMActor(initialState string) *FSMActor {
	return &FSMActor{
		state:     initialState,
		states:    make(map[string]StateReceiver),
		stateData: make(map[string]interface{}),
	}
}

// RegisterState registers a state handler
func (a *FSMActor) RegisterState(name string, receiver StateReceiver) {
	a.states[name] = receiver
}

// SetState transitions to a new state
func (a *FSMActor) SetState(ctx context.Context, newState string, data interface{}) {
	a.mu.Lock()
	defer a.mu.Unlock()

	oldState := a.state
	a.state = newState
	a.stateData[newState] = data

	if receiver, ok := a.states[newState]; ok {
		receiver(ctx, newState, data)
	}
}

// GetState returns the current state
func (a *FSMActor) GetState() string {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.state
}

// Receive handles incoming messages
func (a *FSMActor) Receive(ctx context.Context, msg interface{}) {
	a.mu.Lock()
	state := a.state
	a.mu.Unlock()

	receiver, ok := a.states[state]
	if ok {
		receiver(ctx, state, msg)
	}
}

// PreStart implements Actor
func (a *FSMActor) PreStart(ctx context.Context) error {
	return nil
}

// PostStop implements Actor
func (a *FSMActor) PostStop() {}

// ReceiveTimeoutActor wraps an actor with receive timeout
type ReceiveTimeoutActor struct {
	Actor
	timeout time.Duration
	timer   *time.Timer
	resetCh chan struct{}
}

// NewReceiveTimeoutActor creates a new actor with receive timeout
func NewReceiveTimeoutActor(actor Actor, timeout time.Duration) *ReceiveTimeoutActor {
	return &ReceiveTimeoutActor{
		Actor:   actor,
		timeout: timeout,
		timer:   time.NewTimer(timeout),
		resetCh: make(chan struct{}, 1),
	}
}

// Start starts the timeout monitor
func (a *ReceiveTimeoutActor) Start(ctx context.Context) {
	go func() {
		for {
			select {
			case <-a.timer.C:
				a.Actor.Receive(ctx, ReceiveTimeoutMessage{})
			case <-a.resetCh:
				a.timer.Reset(a.timeout)
			}
		}
	}()
}

// Reset resets the timeout timer
func (a *ReceiveTimeoutActor) Reset() {
	select {
	case a.resetCh <- struct{}{}:
	default:
	}
}

// ReceiveTimeoutMessage is sent when receive times out
type ReceiveTimeoutMessage struct{}

// ActorSelection provides actor selection by path pattern
type ActorSelection struct {
	system  *ActorSystem
	pattern string
}

// Select creates an actor selection
func (s *ActorSystem) Select(pattern string) ActorSelection {
	return ActorSelection{
		system:  s,
		pattern: pattern,
	}
}

// Tell sends a message to all matching actors
func (sel ActorSelection) Tell(msg interface{}) {
	sel.system.mu.RLock()
	defer sel.system.mu.RUnlock()

	for id := range sel.system.actors {
		if matchPattern(id, sel.pattern) {
			cell := sel.system.actors[id]
			cell.Send(msg)
		}
	}
}

// matchPattern matches an actor ID against a pattern
func matchPattern(id, pattern string) bool {
	// Simple pattern matching - supports * wildcard
	if pattern == "*" {
		return true
	}
	if pattern == id {
		return true
	}
	// More sophisticated pattern matching can be added
	return false
}

// ActorMetrics provides metrics for actors
type ActorMetrics struct {
	ActorCount     int32
	MessageCount   int64
	RestartCount   int64
	DeadLetterCount int64
}

// Global metrics
var globalMetrics = &ActorMetrics{}

// IncrementActorCount increments the actor count
func IncrementActorCount() {
	atomic.AddInt32(&globalMetrics.ActorCount, 1)
}

// DecrementActorCount decrements the actor count
func DecrementActorCount() {
	atomic.AddInt32(&globalMetrics.ActorCount, -1)
}

// IncrementMessageCount increments the message count
func IncrementMessageCount() {
	atomic.AddInt64(&globalMetrics.MessageCount, 1)
}

// IncrementRestartCount increments the restart count
func IncrementRestartCount() {
	atomic.AddInt64(&globalMetrics.RestartCount, 1)
}

// IncrementDeadLetterCount increments the dead letter count
func IncrementDeadLetterCount() {
	atomic.AddInt64(&globalMetrics.DeadLetterCount, 1)
}

// GetMetrics returns current metrics
func GetMetrics() ActorMetrics {
	return ActorMetrics{
		ActorCount:     atomic.LoadInt32(&globalMetrics.ActorCount),
		MessageCount:   atomic.LoadInt64(&globalMetrics.MessageCount),
		RestartCount:   atomic.LoadInt64(&globalMetrics.RestartCount),
		DeadLetterCount: atomic.LoadInt64(&globalMetrics.DeadLetterCount),
	}
}
