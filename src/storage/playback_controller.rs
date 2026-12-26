// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Virtual timeline playback controller for Write-Ahead Log records.
//!
//! Features:
//! - Virtual timeline pacing with configurable speed multipliers.
//! - Standard VCR transport controls: `play`, `pause`, `resume`, `stop`, `step`, and `seek`.
//! - Broadcast streaming via `tokio::sync::broadcast` channels.
//! - Deterministic epoch-isolated background task execution.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::task::AbortHandle;

use super::error::WALError;
use super::format::WALFormat;
use super::reader::WALReader;
use super::record::WALRecord;
use super::segmented_reader::SegmentedWALReader;

/// Operational state of the playback timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlaybackState {
    /// Playback is idle.
    Idle,
    /// Playback is actively running.
    Playing {
        /// Active speed multiplier.
        speed_multiplier: f64,
    },
    /// Playback is paused.
    Paused,
    /// Playback is stopped and cursor reset to 0.
    Stopped,
    /// Playback reached the end of the journal.
    Completed,
}

struct Inner {
    records: Vec<WALRecord>,
    cursor: usize,
    state: PlaybackState,
    speed_multiplier: f64,
    epoch: u64,
}

/// Timeline playback controller for historical Write-Ahead Log journals.
pub struct WALPlaybackController {
    inner: Arc<Mutex<Inner>>,
    epoch_counter: Arc<AtomicU64>,
    abort_handle: Option<AbortHandle>,
    sender: broadcast::Sender<WALRecord>,
}

impl WALPlaybackController {
    /// Initializes a playback controller from pre-loaded records.
    #[must_use]
    pub fn new(mut records: Vec<WALRecord>, initial_speed: f64) -> Self {
        records.sort_by_key(|r| r.sequence_number);
        let (sender, _) = broadcast::channel(1024);
        Self {
            inner: Arc::new(Mutex::new(Inner {
                records,
                cursor: 0,
                state: PlaybackState::Idle,
                speed_multiplier: initial_speed.max(0.0),
                epoch: 0,
            })),
            epoch_counter: Arc::new(AtomicU64::new(0)),
            abort_handle: None,
            sender,
        }
    }

    /// Loads records from a single WAL file.
    pub async fn from_file(
        path: &str,
        fmt: WALFormat,
        magic: Option<u32>,
        allow_truncated_tail: bool,
        spd: f64,
    ) -> Result<Self, WALError> {
        let records = WALReader::new(path, fmt, magic, allow_truncated_tail)
            .read_all()
            .await?;
        Ok(Self::new(records, spd))
    }

    /// Loads records across a segmented directory.
    pub async fn from_segmented_directory(
        dir: &str,
        fmt: WALFormat,
        expected_magic: u32,
        spd: f64,
    ) -> Result<Self, WALError> {
        let records = SegmentedWALReader::new(dir, fmt, expected_magic).read_all().await?;
        Ok(Self::new(records, spd))
    }

    /// Subscribes to the broadcast stream of played records.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<WALRecord> {
        self.sender.subscribe()
    }

    /// Starts or resumes playback at the designated speed multiplier.
    pub fn play(&mut self, speed_multiplier: Option<f64>) {
        self.cancel_active_task();
        let new_epoch = self.epoch_counter.fetch_add(1, Ordering::SeqCst) + 1;
        let (speed, inner_clone) = {
            let mut inner = self.inner.lock();
            if let Some(s) = speed_multiplier {
                inner.speed_multiplier = s.max(0.0);
            }
            inner.epoch = new_epoch;
            inner.state = PlaybackState::Playing {
                speed_multiplier: inner.speed_multiplier,
            };
            (inner.speed_multiplier, Arc::clone(&self.inner))
        };
        let sender = self.sender.clone();
        let handle = tokio::spawn(async move {
            Self::run_loop(inner_clone, new_epoch, speed, sender).await;
        });
        self.abort_handle = Some(handle.abort_handle());
    }

    /// Pauses playback at the current record cursor.
    pub fn pause(&mut self) {
        self.cancel_active_task();
        let mut inner = self.inner.lock();
        if matches!(inner.state, PlaybackState::Playing { .. }) {
            inner.state = PlaybackState::Paused;
        }
    }

    /// Resumes playback from paused position.
    pub fn resume(&mut self) {
        if matches!(self.inner.lock().state, PlaybackState::Paused) {
            self.play(None);
        }
    }

    /// Stops playback, terminates background task, and rewinds cursor to 0.
    pub fn stop(&mut self) {
        self.cancel_active_task();
        let mut inner = self.inner.lock();
        inner.cursor = 0;
        inner.state = PlaybackState::Stopped;
    }

    /// Adjusts the playback speed multiplier dynamically.
    pub fn set_speed(&mut self, multiplier: f64) {
        let is_playing = {
            let mut inner = self.inner.lock();
            inner.speed_multiplier = multiplier.max(0.0);
            matches!(inner.state, PlaybackState::Playing { .. })
        };
        if is_playing {
            self.play(Some(multiplier));
        }
    }

    /// Steps forward by `count` records synchronously without pacing delay.
    pub fn step(&mut self, count: usize) -> Vec<WALRecord> {
        self.cancel_active_task();
        let mut inner = self.inner.lock();
        let mut stepped = Vec::new();
        let target = (inner.cursor + count).min(inner.records.len());
        while inner.cursor < target {
            let rec = inner.records[inner.cursor].clone();
            stepped.push(rec.clone());
            let _ = self.sender.send(rec);
            inner.cursor += 1;
        }
        inner.state = if inner.cursor >= inner.records.len() {
            PlaybackState::Completed
        } else {
            PlaybackState::Paused
        };
        stepped
    }

    fn seek_by_key<K: Ord>(&mut self, key: K, key_fn: impl Fn(&WALRecord) -> K) {
        let was_playing = {
            let mut inner = self.inner.lock();
            if inner.records.is_empty() {
                return;
            }
            let mut low = 0;
            let mut high = inner.records.len() - 1;
            let mut best = 0;
            while low <= high {
                let mid = low + (high - low) / 2;
                if key_fn(&inner.records[mid]) <= key {
                    best = mid;
                    low = mid + 1;
                } else if mid == 0 {
                    break;
                } else {
                    high = mid - 1;
                }
            }
            inner.cursor = best;
            matches!(inner.state, PlaybackState::Playing { .. })
        };
        if was_playing {
            self.play(None);
        }
    }

    /// Seeks the timeline cursor to the record nearest to `target_millis`.
    pub fn seek_timestamp(&mut self, target_millis: i64) {
        self.seek_by_key(target_millis, |r| r.timestamp_millis);
    }

    /// Seeks the timeline cursor to the record with the given `sequence_number`.
    pub fn seek_sequence(&mut self, sequence_number: u64) {
        self.seek_by_key(sequence_number, |r| r.sequence_number);
    }

    /// Returns timeline progress: `(cursor, total_records, current_record)`.
    #[must_use]
    pub fn progress(&self) -> (usize, usize, Option<WALRecord>) {
        let inner = self.inner.lock();
        (
            inner.cursor,
            inner.records.len(),
            inner.records.get(inner.cursor).cloned(),
        )
    }

    /// Returns the current playback state.
    #[must_use]
    pub fn state(&self) -> PlaybackState {
        self.inner.lock().state.clone()
    }

    /// Returns the current playback cursor position.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.inner.lock().cursor
    }

    /// Returns the active speed multiplier.
    #[must_use]
    pub fn speed_multiplier(&self) -> f64 {
        self.inner.lock().speed_multiplier
    }

    fn cancel_active_task(&mut self) {
        if let Some(handle) = self.abort_handle.take() {
            handle.abort();
        }
        self.epoch_counter.fetch_add(1, Ordering::SeqCst);
    }

    async fn run_loop(inner: Arc<Mutex<Inner>>, epoch: u64, speed: f64, tx: broadcast::Sender<WALRecord>) {
        loop {
            let (record, delay) = {
                let locked = inner.lock();
                if locked.epoch != epoch || locked.cursor >= locked.records.len() {
                    break;
                }
                let cur = locked.records[locked.cursor].clone();
                let delay = if locked.cursor > 0 && speed > 0.0 {
                    let prev_ts = locked.records[locked.cursor - 1].timestamp_millis;
                    let sec = ((cur.timestamp_millis - prev_ts).max(0) as f64 / 1000.0) / speed;
                    if sec >= 0.001 {
                        Some(Duration::from_secs_f64(sec))
                    } else {
                        None
                    }
                } else {
                    None
                };
                (cur, delay)
            };
            if let Some(d) = delay {
                tokio::time::sleep(d).await;
            }
            {
                let mut locked = inner.lock();
                if locked.epoch != epoch {
                    return;
                }
                if locked.cursor < locked.records.len() {
                    let _ = tx.send(record);
                    locked.cursor += 1;
                    if locked.cursor >= locked.records.len() {
                        locked.state = PlaybackState::Completed;
                        return;
                    }
                }
            }
        }
        let mut locked = inner.lock();
        if locked.epoch == epoch && locked.cursor >= locked.records.len() {
            locked.state = PlaybackState::Completed;
        }
    }
}

impl Drop for WALPlaybackController {
    fn drop(&mut self) {
        self.cancel_active_task();
    }
}
