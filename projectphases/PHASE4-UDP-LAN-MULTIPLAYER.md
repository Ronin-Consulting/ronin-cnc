# Phase 4: UDP LAN Multiplayer

## Overview
Implement UDP-based LAN multiplayer to enable testing of the multiplayer codebase. This phase focuses on getting **up to 8 players** on the same local network playing together, while explicitly disabling all other networking systems (IPX, Modem/Serial, WOL, Internet).

## Goals
1. **Primary**: Up to 8 players on the same LAN can start and complete a multiplayer game
2. **Secondary**: Clean abstraction layer for future networking improvements
3. **Non-Goal**: Internet play, NAT traversal, matchmaking servers (deferred to future phase)

## Player Limits (From Original Code)

The game architecture supports up to 8 players. Key constants from the codebase:

| Constant | Value | Location | Purpose |
|----------|-------|----------|---------|
| `MAX_PLAYERS` | 8 | `defines.h:3534` | Maximum total players |
| `CONNECT_MAX` | 7 | `ipxmgr.h:140` | Max connections (you + 7 others = 8) |
| `Rule.MaxPlayers` | 8 | `rules.cpp:173` | Configurable via INI |
| `HOUSE_MULTI1-8` | 8 slots | `defines.h:1153-1160` | Multiplayer house assignments |

The `UDPManagerClass` must support `CONNECT_MAX` (7) simultaneous connections to allow full 8-player games.

## Current State Assessment

### Networking Systems Status
| System | Current State | Phase 4 Action |
|--------|---------------|----------------|
| IPX | Disabled (`PORTABLE=1`) | Keep disabled, remove UI option |
| TCP/IP (UDP) | Partial implementation | **Enable and complete** |
| TCP/IP (TCP) | Partial implementation | Disable for now |
| Modem/Serial | Disabled | Keep disabled, remove UI option |
| WOL (Westwood Online) | Not compiled | Keep disabled |
| TEN/MPath | Not compiled | Keep disabled |

### Existing Code to Leverage
| Component | File(s) | Status | Notes |
|-----------|---------|--------|-------|
| UDP Sockets | `wspudp.cpp` | 80% complete | Needs POSIX fixes |
| Connection Protocol | `connect.cpp`, `connmgr.cpp` | Complete | ACK/retry, CRC working |
| Packet Buffering | `combuf.cpp` | Complete | Queue management |
| Session State | `session.cpp` | Complete | Player tracking, game state |
| Network UI | `netdlg.cpp`, `mplayer.cpp` | Complete | Needs menu adjustments |

## Architecture

### New Class: UDPManagerClass

```
ConnManClass (abstract base - existing)
    ├── IPXManagerClass (disabled)
    ├── NullModemClass (disabled)
    └── UDPManagerClass (NEW)
            ├── Uses UDPInterfaceClass for sockets
            ├── Implements LAN broadcast discovery
            └── Manages player connections
```

### Network Flow (8-Player Architecture)

```
                                    LAN (UDP Broadcast)
                                          │
          ┌───────────────────────────────┼───────────────────────────────┐
          │                               │                               │
          ▼                               ▼                               ▼
┌─────────────────┐             ┌─────────────────┐             ┌─────────────────┐
│  Host (Player 1)│◄───────────▶│ Client (Player 2)│◄───────────▶│ Client (Player 3)│
│  UDPManager     │             │  UDPManager     │             │  UDPManager     │
│  Connections[7] │             │  Connections[7] │             │  Connections[7] │
└─────────────────┘             └─────────────────┘             └─────────────────┘
          ▲                               ▲                               ▲
          │                               │                               │
          └───────────────────────────────┴───────────────────────────────┘
                              ... up to 8 players total
                              (full mesh P2P topology)

Each player maintains up to CONNECT_MAX (7) connections to other players.
Game packets are sent directly between peers after initial discovery via host.
```

### Discovery Protocol

```
1. Host broadcasts: GAME_ANNOUNCE packet (UDP port 8000)
   - Game name, map, player count, settings

2. Client receives broadcast, shows in game list

3. Client sends: GAME_JOIN_REQUEST to host's IP

4. Host responds: GAME_JOIN_ACCEPT or GAME_JOIN_REJECT

5. Both switch to direct UDP communication for game packets
```

## Implementation Stages

### Stage 1: Foundation (Week 1)
- [ ] Create `udpmgr.h` / `udpmgr.cpp` - UDPManagerClass skeleton
- [ ] Add POSIX socket compatibility to `wspudp.cpp`
  - Replace `#ifdef WIN32` blocks with cross-platform code
  - Use `<sys/socket.h>`, `<netinet/in.h>` on Unix
- [ ] Create `PORTABLE_NETWORK` define to enable UDP without full PORTABLE restrictions
- [ ] Verify UDP sockets can send/receive on localhost

**Test Milestone**: Two instances can exchange raw UDP packets on localhost

### Stage 2: Connection Manager (Week 2)
- [ ] Implement `UDPManagerClass` inheriting from `ConnManClass`
- [ ] Add broadcast send capability (255.255.255.255 or subnet broadcast)
- [ ] Add broadcast receive capability (bind to INADDR_ANY)
- [ ] Implement connection array for up to `CONNECT_MAX` (7) connections
- [ ] Implement connection tracking (map IP:port to player ID)
- [ ] Handle packet routing to correct connection

**Test Milestone**: Host can broadcast, multiple clients can receive and respond

### Stage 3: Discovery Protocol (Week 3)
- [ ] Define `UDP_GAME_ANNOUNCE` packet structure
- [ ] Define `UDP_GAME_JOIN_REQUEST` / `UDP_GAME_JOIN_ACCEPT` packets
- [ ] Host periodically broadcasts game availability
- [ ] Client maintains list of discovered games
- [ ] Implement join handshake

**Test Milestone**: Client can discover and join a host's game lobby

### Stage 4: UI Integration (Week 4)
- [ ] Modify `mplayer.cpp` to show only "Network (LAN)" option
- [ ] Hide/disable IPX, Modem, Internet, WOL menu items
- [ ] Update `netdlg.cpp` game browser to use UDP discovery
- [ ] Show discovered LAN games in list
- [ ] Implement host game dialog

**Test Milestone**: Full UI flow from main menu to multiplayer lobby

### Stage 5: Game Session (Week 5-6)
- [ ] Connect `UDPManagerClass` to existing packet protocol
- [ ] Test frame synchronization between 2 players (initial validation)
- [ ] Verify game commands transmit correctly to all connected players
- [ ] Handle player disconnect gracefully (mid-game drop)
- [ ] Test game completion (win/lose) with multiple players
- [ ] Scale up to 4 players, then 8 players

**Test Milestone**: 2-8 players can play a complete skirmish game

### Stage 6: Polish & Testing (Week 7-8)
- [ ] Stress test with poor network conditions (packet loss simulation)
- [ ] Test full 8-player games on LAN
- [ ] Verify AI players work alongside human players (humans + AI ≤ 8)
- [ ] Add connection quality indicator for each player
- [ ] Error messages for common issues (port blocked, no games found, lobby full)
- [ ] Test late-join rejection when game is full
- [ ] Documentation for users

**Test Milestone**: Reliable 8-player multiplayer experience on real LAN

## Key Files to Modify

### New Files to Create
| File | Purpose |
|------|---------|
| `RA/udpmgr.h` | UDPManagerClass header |
| `RA/udpmgr.cpp` | UDPManagerClass implementation |
| `RA/udpaddr.h` | UDP address structure (IP:port) |

### Existing Files to Modify
| File | Changes |
|------|---------|
| `RA/wspudp.cpp` | Add POSIX socket support |
| `RA/wsproto.cpp` | Add POSIX socket support |
| `RA/mplayer.cpp` | Simplify menu to LAN-only |
| `RA/netdlg.cpp` | Use UDP discovery instead of IPX |
| `RA/session.cpp` | Add `GAME_UDP` type, integrate UDPManager |
| `RA/session.h` | Add `GAME_UDP` enum value |
| `CMakeLists.txt` | Add new source files, conditional compile flags |

### Files to Disable/Stub
| File | Action |
|------|--------|
| `RA/ipxmgr.cpp` | Ensure returns false, consider not linking |
| `RA/ipx.cpp` | Keep disabled |
| `RA/nullmgr.cpp` | Ensure returns false |
| `RA/internet.cpp` | Disable WChat/Westwood server connections |
| `RA/wol_*.cpp` | Keep not compiled |

## Technical Details

### UDP Port Selection
```cpp
#define UDP_PORT_GAME      8000   // Main game communication
#define UDP_PORT_BROADCAST 8001   // Discovery broadcasts (optional separate port)
```

### Packet Header (extends existing CommHeaderType)
```cpp
struct UDPPacketHeader {
    uint32_t magic;        // 'RAUD' - Red Alert UDP
    uint16_t version;      // Protocol version for compatibility
    uint16_t type;         // Packet type
    uint32_t sequence;     // For ACK/ordering
    uint32_t timestamp;    // For latency measurement
};
```

### Discovery Packet
```cpp
struct UDPGameAnnounce {
    UDPPacketHeader header;
    char game_name[32];
    char map_name[32];
    uint8_t current_players;       // 1-8 (humans currently in lobby)
    uint8_t max_players;           // Typically MAX_PLAYERS (8)
    uint8_t ai_players;            // AI slots reserved
    uint16_t game_options;         // Bitfield for settings
    uint32_t host_ip;              // For direct response
    uint16_t host_port;
};
```

### Connection Array (matches IPXManagerClass pattern)
```cpp
// In UDPManagerClass - mirrors ipxmgr.h structure
#define CONNECT_MAX  7   // Max connections (you + 7 = 8 players)

class UDPManagerClass : public ConnManClass {
    UDPConnClass* Connection[CONNECT_MAX];  // Array of connection objects
    int NumConnections;                      // Current connection count
    // ...
};
```

### Socket Portability Layer
```cpp
// In wspudp.cpp - replace WIN32 blocks with:
#ifdef _WIN32
    #include <winsock2.h>
    typedef SOCKET socket_t;
    #define SOCKET_ERROR_CODE WSAGetLastError()
#else
    #include <sys/socket.h>
    #include <netinet/in.h>
    #include <arpa/inet.h>
    #include <unistd.h>
    typedef int socket_t;
    #define INVALID_SOCKET -1
    #define SOCKET_ERROR -1
    #define SOCKET_ERROR_CODE errno
    #define closesocket close
#endif
```

## Testing Strategy

### Local Testing (Single Machine)
1. Run two game instances on same machine
2. Use localhost (127.0.0.1) for initial testing
3. Verify packet flow with debug logging

### LAN Testing (2 Players)
1. Host on Machine A, join from Machine B
2. Test on same subnet
3. Verify discovery works across network

### LAN Testing (8 Players)
1. Use combination of physical machines and VMs if needed
2. Test with 4 humans + 4 AI players
3. Test with 8 human players (requires 8 machines/VMs)
4. Measure packet rates and latency at full capacity
5. Verify all players stay synchronized through entire game

### Stress Testing
```bash
# Simulate packet loss (macOS/Linux)
sudo tc qdisc add dev eth0 root netem loss 5%

# Or use comcast tool
comcast --device=en0 --packet-loss=5%
```

### Debug Logging
Add verbose logging controlled by define:
```cpp
#define UDP_DEBUG 1

#if UDP_DEBUG
    #define UDP_LOG(fmt, ...) printf("[UDP] " fmt "\n", ##__VA_ARGS__)
#else
    #define UDP_LOG(fmt, ...)
#endif
```

## Success Criteria

### Minimum Viable (Phase Complete)
- [ ] Up to 8 players can play a skirmish match on LAN
- [ ] Game browser shows available LAN games with current/max player count
- [ ] Connection is stable for 30+ minute games
- [ ] Clean disconnect handling (player drops don't crash remaining players)
- [ ] AI players can fill remaining slots (humans + AI ≤ 8)

### Extended Goals
- [ ] Connection quality indicator per player in UI
- [ ] Auto-reconnect on brief network hiccup
- [ ] Map/settings sync validation before game start
- [ ] Host migration if host disconnects (advanced)

## Risks and Mitigations

| Risk | Probability | Impact | Mitigation |
|------|-------------|--------|------------|
| Frame desync between players | Medium | High | Extensive logging, compare game state checksums |
| Firewall blocks UDP | Medium | Medium | Document port forwarding, try common ports |
| Broadcast not reaching subnet | Low | Medium | Fallback to manual IP entry |
| Performance issues with many packets | Low | Medium | Optimize packet size, batch updates |
| 8-player bandwidth saturation | Medium | Medium | Each player sends to all others (N×N-1 packets); test on real hardware |
| Synchronization complexity at 8 players | Medium | High | Start with 2-player testing, scale up gradually |
| Late-joiner handling | Low | Low | Only allow joins in lobby, not mid-game |

## Dependencies

### Required
- Working single-player game (baseline)
- Two machines on same LAN (or virtual network for testing)

### For Full 8-Player Testing
- 8 machines/VMs on same LAN, or
- 4 machines running 2 instances each (windowed mode), or
- Combination of physical + virtual machines

### Optional
- Wireshark for packet inspection
- Network simulation tools for stress testing
- VM software (VirtualBox, Parallels, VMware) for scaling up test players

## Future Phases (Out of Scope)

These are explicitly deferred:
- Internet play (NAT traversal, STUN/TURN)
- Matchmaking server
- Player accounts/rankings
- Spectator mode
- Replay sharing

## References

- [BSD Sockets Tutorial](https://beej.us/guide/bgnet/)
- [UDP Multicast](https://en.wikipedia.org/wiki/Multicast) - for discovery
- [OpenRA Networking](https://github.com/OpenRA/OpenRA/wiki/Networking) - architecture reference
- [Gaffer On Games - Networking](https://gafferongames.com/post/udp_vs_tcp/) - game networking best practices

## Estimated Timeline

| Stage | Duration | Cumulative |
|-------|----------|------------|
| Stage 1: Foundation | 1 week | Week 1 |
| Stage 2: Connection Manager | 1 week | Week 2 |
| Stage 3: Discovery Protocol | 1 week | Week 3 |
| Stage 4: UI Integration | 1 week | Week 4 |
| Stage 5: Game Session | 2 weeks | Week 6 |
| Stage 6: Polish & Testing | 2 weeks | Week 8 |

**Total Estimated Time: 6-8 weeks**
