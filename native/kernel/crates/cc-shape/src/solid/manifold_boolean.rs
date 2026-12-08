// Copyright 2026 Lars Brubaker
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

// manifold_boolean.rs — Manifold's boolean operations: the two-operand
// booleans with their engine / winding-rule / cancellation / progress
// variants, the pairwise batch fold, plane splits and trims built on a
// half-space cutter, and the `+` / `-` / `^` operator overloads (C++
// `operator+`, `operator-`, `operator^`). A child module of manifold.rs so
// it can reach the private `imp` field; the kernels are in boolean3.rs and,
// for the robust engine, src/robust.

use super::Manifold;
use crate::solid::boolean3;
use crate::solid::linalg::{normalize, Vec3};
use crate::solid::math;
use crate::solid::types::{Error, OpType};

impl Manifold {
    /// Apply batch boolean operations on a list of manifolds.
    pub fn batch_boolean(manifolds: &[Self], op: OpType) -> Self {
        if manifolds.is_empty() {
            return Self::empty();
        }
        let mut result = manifolds[0].clone();
        for m in &manifolds[1..] {
            result = result.boolean(m, op);
        }
        result
    }

    pub fn boolean(&self, other: &Self, op: OpType) -> Self {
        // Parity: the library has one boolean engine; this always runs it.
        self.boolean_with_token(other, op, None)
    }

    /// [`Manifold::boolean`] with cooperative cancellation.
    ///
    /// Pass `None` for the uncancellable behaviour of [`Manifold::boolean`] —
    /// that path is unchanged and touches no atomics. With `Some(token)`, a
    /// cancel requested from any thread (before or during the call) makes this
    /// return an empty manifold whose [`Manifold::status`] is
    /// [`Error::Cancelled`], mirroring the C++ `ExecutionContext` contract.
    pub fn boolean_with_token(
        &self,
        other: &Self,
        op: OpType,
        token: Option<&crate::solid::cancel::CancelToken>,
    ) -> Self {
        Self::from_impl(boolean3::boolean_with_token(
            &self.imp, &other.imp, op, token,
        ))
    }

    pub fn union(&self, other: &Self) -> Self {
        self.boolean(other, OpType::Add)
    }

    pub fn difference(&self, other: &Self) -> Self {
        self.boolean(other, OpType::Subtract)
    }

    pub fn intersection(&self, other: &Self) -> Self {
        self.boolean(other, OpType::Intersect)
    }
}

// Operator overloads: + for union, - for difference, ^ for intersection
// Matches C++ operator+(Manifold), operator-(Manifold), operator^(Manifold)

