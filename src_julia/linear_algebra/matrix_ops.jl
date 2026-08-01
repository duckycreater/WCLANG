"""
    MatrixOps.jl - Linear Algebra Module

This module provides comprehensive linear algebra operations including:
- LU decomposition with partial pivoting
- QR decomposition (Gram-Schmidt, Householder)
- Cholesky decomposition
- Eigenvalue computation (power iteration, QR algorithm)
- SVD (thin SVD using one-sided Jacobi)
- Matrix inverse and determinant
- Condition number and norms
- Linear system solver

# Examples

```julia
using WClangScientific.LinearAlgebra

# LU decomposition
A = rand(5, 5)
L, U, P = lu_decomposition(A)
x = solve_lu(L, U, P, b)

# QR decomposition
Q, R = qr_householder(A)

# Eigenvalues
evals, evecs = eig_power_iteration(A)

# SVD
U, S, V = svd_jacobi(A)
```

# References

- Golub, G. H., & Van Loan, C. F. (2013). Matrix Computations
- Trefethen, L. N., & Bau, D. (1997). Numerical Linear Algebra
- Watkins, D. S. (2002). Fundamentals of Matrix Computations
"""
module MatrixOps

using LinearAlgebra: LinearAlgebra, norm, dot, transpose, I

export
    # Decompositions
    lu_decomposition, lu_solve,
    qr_gram_schmidt, qr_householder, qr_solve,
    cholesky_decomposition, cholesky_solve,
    eig_power_iteration, eig_qr_algorithm, eig_symmetric,
    svd_jacobi, svd_one_sided,
    
    # Matrix operations
    matrix_inverse, matrix_determinant, condition_number,
    
    # Norms
    norm_l1, norm_l2, norm_frobenius, norm_inf,
    
    # Linear system
    solve_linear, solve_iterative,
    
    # Utilities
    is_positive_definite, is_symmetric, householder_reflection

# ============================================================================
# Type Definitions
# ============================================================================

"""
    LUResult

Result of LU decomposition with partial pivoting.

# Fields
- `L::Matrix{Float64}`: Lower triangular matrix
- `U::Matrix{Float64}`: Upper triangular matrix
- `P::Matrix{Float64}`: Permutation matrix
- `pivots::Vector{Int}`: Pivot indices

# Example
```julia
L, U, P = lu_decomposition(A)
# Ax = b → PLU x = Pb → LU x = Pb → solve for x
y = forward_sub(L, P * b)
x = backward_sub(U, y)
```
"""
struct LUResult
    L::Matrix{Float64}
    U::Matrix{Float64}
    P::Matrix{Float64}
    pivots::Vector{Int}
end

"""
    QRResult

Result of QR decomposition.

# Fields
- `Q::Matrix{Float64}`: Orthogonal matrix
- `R::Matrix{Float64}`: Upper triangular matrix
"""
struct QRResult
    Q::Matrix{Float64}
    R::Matrix{Float64}
end

"""
    EigenResult

Result of eigenvalue computation.

# Fields
- `values::Vector{ComplexF64}`: Eigenvalues
- `vectors::Matrix{ComplexF64}`: Eigenvectors (columns)
"""
struct EigenResult
    values::Vector{ComplexF64}
    vectors::Matrix{ComplexF64}
end

"""
    SVDResult

Result of Singular Value Decomposition.

# Fields
- `U::Matrix{Float64}`: Left singular vectors
- `S::Vector{Float64}`: Singular values
- `V::Matrix{Float64}`: Right singular vectors (transposed)
"""
struct SVDResult
    U::Matrix{Float64}
    S::Vector{Float64}
    V::Matrix{Float64}
end

# ============================================================================
# LU Decomposition
# ============================================================================

"""
    lu_decomposition(A::Matrix{Float64}) -> LUResult

LU decomposition with partial pivoting.

Computes PA = LU where P is a permutation matrix, L is lower triangular
with unit diagonal, and U is upper triangular.

# Arguments
- `A::Matrix{Float64}`: Input matrix (m × n, m ≥ n for overdetermined)

# Returns
- `LUResult` containing L, U, P, pivots

# Example
```julia
A = [4.0 3; 6 3]
L, U, P, pivots = lu_decomposition(A)
# Solve Ax = b
b = [1.0, 2.0]
y = forward_sub(L, P * b)
x = backward_sub(U, y)
```
"""
function lu_decomposition(A::Matrix{Float64})::LUResult
    m, n = size(A)
    
    # Copy input
    U = copy(A)
    L = Matrix{Float64}(I, m, n)
    P = Matrix{Float64}(I, m, m)
    pivots = Vector{Int}(1:m)
    
    for k in 1:min(m, n)
        # Find pivot
        abs_U = abs.(U[k:m, k])
        pivot_idx = k - 1 + argmax(abs_U)
        
        # Swap rows in U, P
        if pivot_idx != k
            U[[k, pivot_idx], :] = U[[pivot_idx, k], :]
            P[[k, pivot_idx], :] = P[[pivot_idx, k], :]
            pivots[[k, pivot_idx]] = pivots[[pivot_idx, k]]
        end
        
        # Check for zero pivot
        if abs(U[k, k]) < eps(Float64)
            continue
        end
        
        # Eliminate below pivot
        for i in k+1:m
            factor = U[i, k] / U[k, k]
            L[i, k] = factor
            for j in k:n
                U[i, j] -= factor * U[k, j]
            end
        end
    end
    
    return LUResult(L, U, P, pivots)
end

"""
    forward_sub(L::Matrix{Float64}, b::Vector{Float64}) -> Vector{Float64}

Forward substitution for Ly = b where L is lower triangular.
"""
function forward_sub(L::Matrix{Float64}, b::Vector{Float64})::Vector{Float64}
    n = length(b)
    y = zeros(Float64, n)
    
    for i in 1:n
        y[i] = b[i]
        for j in 1:i-1
            y[i] -= L[i, j] * y[j]
        end
    end
    
    return y
end

"""
    backward_sub(U::Matrix{Float64}, y::Vector{Float64}) -> Vector{Float64}

Backward substitution for Ux = y where U is upper triangular.
"""
function backward_sub(U::Matrix{Float64}, y::Vector{Float64})::Vector{Float64}
    n = length(y)
    x = zeros(Float64, n)
    
    for i in n:-1:1
        x[i] = y[i]
        for j in i+1:n
            x[i] -= U[i, j] * x[j]
        end
        x[i] /= U[i, i]
    end
    
    return x
end

"""
    lu_solve(lu::LUResult, b::Vector{Float64}) -> Vector{Float64}

Solve linear system Ax = b using LU decomposition.
"""
function lu_solve(lu::LUResult, b::Vector{Float64})::Vector{Float64}
    # Apply permutation
    Pb = lu.P * b
    
    # Forward substitution: Ly = Pb
    y = forward_sub(lu.L, Pb)
    
    # Backward substitution: Ux = y
    x = backward_sub(lu.U, y)
    
    return x
end

"""
    solve_linear(A::Matrix{Float64}, b::Vector{Float64}) -> Vector{Float64}

Solve linear system Ax = b.

# Example
```julia
A = [4.0 2; 3 2]
b = [1.0, 2.0]
x = solve_linear(A, b)
```
"""
function solve_linear(A::Matrix{Float64}, b::Vector{Float64})::Vector{Float64}
    lu = lu_decomposition(A)
    return lu_solve(lu, b)
end

# ============================================================================
# QR Decomposition
# ============================================================================

"""
    qr_gram_schmidt(A::Matrix{Float64}) -> QRResult

QR decomposition using modified Gram-Schmidt orthogonalization.

# Arguments
- `A::Matrix{Float64}`: Input matrix (m × n, m ≥ n)

# Returns
- `QRResult` with Q (orthogonal m × n) and R (upper triangular n × n)

# Example
```julia
Q, R = qr_gram_schmidt(rand(5, 3))
A_approx = Q * R
```
"""
function qr_gram_schmidt(A::Matrix{Float64})::QRResult
    m, n = size(A)
    
    Q = zeros(Float64, m, n)
    R = zeros(Float64, n, n)
    
    for j in 1:n
        v = A[:, j]
        
        # Orthogonalize against previous columns
        for i in 1:j-1
            R[i, j] = dot(Q[:, i], A[:, j])
            v = v - R[i, j] * Q[:, i]
        end
        
        # Normalize
        R[j, j] = norm(v)
        if R[j, j] > eps(Float64)
            Q[:, j] = v / R[j, j]
        else
            Q[:, j] = zeros(m)
        end
    end
    
    return QRResult(Q, R)
end

"""
    qr_householder(A::Matrix{Float64}) -> QRResult

QR decomposition using Householder reflections.

More numerically stable than Gram-Schmidt for ill-conditioned matrices.

# Example
```julia
Q, R = qr_householder(rand(5, 3))
@assert norm(Q * R - A) < 1e-10
```
"""
function qr_householder(A::Matrix{Float64})::QRResult
    m, n = size(A)
    
    # Copy for in-place computation
    A_work = copy(A)
    Q = Matrix{Float64}(I, m, m)
    
    for j in 1:min(m, n)
        # Extract column below diagonal
        x = A_work[j:m, j]
        norm_x = norm(x)
        
        if norm_x < eps(Float64)
            continue
        end
        
        # Sign flip for stability
        sigma = x[1] >= 0 ? -norm_x : norm_x
        
        # Householder vector
        u = copy(x)
        u[1] -= sigma
        u_norm = norm(u)
        if u_norm > eps(Float64)
            u /= u_norm
        end
        
        # Apply Householder transformation
        # A[j:m, j:n] = (I - 2uu^T) * A[j:m, j:n]
        A_work[j:m, j:n] -= 2 * u * (u' * A_work[j:m, j:n])
        
        # Build Q implicitly (product of reflectors)
        if j == 1
            Q_work = Matrix{Float64}(I, m, m)
        else
            Q_work = Matrix{Float64}(I, m, m)
        end
        
        # Apply to Q
        Q[j:m, :] .-= 2 * u * (u' * Q[j:m, :])
    end
    
    # Extract R
    R = zeros(Float64, m, n)
    for i in 1:min(m, n)
        R[i, i:n] = A_work[i, i:n]
    end
    
    return QRResult(Q, R[1:n, :])
end

"""
    householder_reflection(v::Vector{Float64}) -> Tuple{Vector{Float64}, Float64}

Compute Householder reflection vector and coefficient.

Given vector v, computes u such that H = I - 2uu^T reflects v to -σe₁.

# Returns
- `u`: Unit Householder vector
- `σ`: Reflection coefficient
"""
function householder_reflection(v::Vector{Float64})::Tuple{Vector{Float64},Float64}
    norm_v = norm(v)
    sigma = v[1] >= 0 ? -norm_v : norm_v
    u = copy(v)
    u[1] -= sigma
    u_norm = norm(u)
    if u_norm > eps(Float64)
        u /= u_norm
    end
    return u, sigma
end

"""
    qr_solve(qr::QRResult, b::Vector{Float64}) -> Vector{Float64}

Solve least squares problem Ax ≈ b using QR decomposition.

For overdetermined systems, minimizes ||Ax - b||₂.
"""
function qr_solve(qr::QRResult, b::Vector{Float64})::Vector{Float64}
    # Compute Q^T * b
    c = qr.Q' * b
    
    # Solve R * x = c (only upper part)
    n = length(qr.S)
    x = backward_sub(UpperTriangular(qr.R[1:n, 1:n]), c[1:n])
    
    return x
end

# ============================================================================
# Cholesky Decomposition
# ============================================================================

"""
    cholesky_decomposition(A::Matrix{Float64}) -> Matrix{Float64}

Cholesky decomposition for symmetric positive definite matrices.

Computes A = L * L^T where L is lower triangular.

# Arguments
- `A::Matrix{Float64}`: Symmetric positive definite matrix

# Returns
- `L`: Lower triangular matrix

# Example
```julia
A = [4.0 2; 2 3]
L = cholesky_decomposition(A)
@assert norm(L * L' - A) < 1e-10
```
"""
function cholesky_decomposition(A::Matrix{Float64})::Matrix{Float64}
    n = size(A, 1)
    L = zeros(Float64, n, n)
    
    for i in 1:n
        for j in 1:i
            sum_val = 0.0
            if i == j
                for k in 1:j-1
                    sum_val += L[j, k]^2
                end
                L[j, j] = sqrt(A[j, j] - sum_val)
            else
                for k in 1:j-1
                    sum_val += L[i, k] * L[j, k]
                end
                L[i, j] = (A[i, j] - sum_val) / L[j, j]
            end
        end
    end
    
    return L
end

"""
    cholesky_solve(L::Matrix{Float64}, b::Vector{Float64}) -> Vector{Float64}

Solve Ax = b where A = L * L^T via Cholesky decomposition.
"""
function cholesky_solve(L::Matrix{Float64}, b::Vector{Float64})::Vector{Float64}
    # Forward substitution: L * y = b
    n = length(b)
    y = zeros(Float64, n)
    for i in 1:n
        y[i] = b[i]
        for j in 1:i-1
            y[i] -= L[i, j] * y[j]
        end
        y[i] /= L[i, i]
    end
    
    # Backward substitution: L^T * x = y
    x = zeros(Float64, n)
    for i in n:-1:1
        x[i] = y[i]
        for j in i+1:n
            x[i] -= L[j, i] * x[j]
        end
        x[i] /= L[i, i]
    end
    
    return x
end

"""
    is_positive_definite(A::Matrix{Float64}) -> Bool

Check if matrix is symmetric positive definite by attempting Cholesky.
"""
function is_positive_definite(A::Matrix{Float64})::Bool
    try
        L = cholesky_decomposition(A)
        return true
    catch
        return false
    end
end

"""
    is_symmetric(A::Matrix{Float64}; tol::Float64=1e-10) -> Bool

Check if matrix is symmetric within tolerance.
"""
function is_symmetric(A::Matrix{Float64}; tol::Float64=1e-10)::Bool
    return norm(A - A') < tol
end

# ============================================================================
# Eigenvalue Computation
# ============================================================================

"""
    eig_power_iteration(A::Matrix{Float64}; max_iter::Int=1000, tol::Float64=1e-10)

Power iteration for dominant eigenvalue.

# Arguments
- `A`: Square matrix
- `max_iter`: Maximum iterations
- `tol`: Convergence tolerance

# Returns
- `Tuple{Float64, Vector{Float64}}`: (dominant eigenvalue, eigenvector)

# Example
```julia
A = [0.5 0.5; 0.5 0.5]
lambda, v = eig_power_iteration(A)
```
"""
function eig_power_iteration(A::Matrix{Float64}; 
                              max_iter::Int=1000, 
                              tol::Float64=1e-10)::Tuple{Float64,Vector{Float64}}
    n = size(A, 1)
    v = randn(n)
    v /= norm(v)
    
    lambda_old = 0.0
    
    for _ in 1:max_iter
        v_new = A * v
        lambda = dot(v, v_new)
        v_new /= norm(v_new)
        
        if abs(lambda - lambda_old) < tol
            break
        end
        
        v = v_new
        lambda_old = lambda
    end
    
    return lambda, v
end

"""
    eig_deflation(A::Matrix{Float64}, lambda::Float64, v::Vector{Float64}) -> Matrix{Float64}

Deflate matrix by removing known eigenvalue-eigenvector pair.

M' = A - λ * v * v^T / (v^T * v)
"""
function eig_deflation(A::Matrix{Float64}, lambda::Float64, v::Vector{Float64})::Matrix{Float64}
    n = length(v)
    v_norm2 = dot(v, v)
    return A - (lambda / v_norm2) * v * v'
end

"""
    eig_qr_algorithm(A::Matrix{Float64}; max_iter::Int=100, tol::Float64=1e-10) -> EigenResult

QR algorithm for all eigenvalues.

Uses shifted QR iteration with Wilkinson's shift.
"""
function eig_qr_algorithm(A::Matrix{Float64}; 
                          max_iter::Int=100, 
                          tol::Float64=1e-10)::EigenResult
    n = size(A, 1)
    A_work = copy(A)
    
    for iter in 1:max_iter
        # Check convergence (off-diagonal elements small)
        max_off = 0.0
        for i in 1:n-1
            for j in i+1:n
                max_off = max(max_off, abs(A_work[i, j]))
            end
        end
        
        if max_off < tol
            break
        end
        
        # Wilkinson's shift: eigenvalue of trailing 2x2
        if n >= 2
            m = n
            d = (A_work[m-1, m-1] - A_work[m, m]) / 2
            s = A_work[m, m-1]^2
            sigma = A_work[m, m] + d - sign(d) * sqrt(d^2 + s)
            
            # Shift
            A_work -= sigma * I
        end
        
        # QR decomposition
        qr = qr_gram_schmidt(A_work)
        A_work = qr.R * qr.Q
        
        # Unshift
        if n >= 2
            A_work += sigma * I
        end
    end
    
    # Extract eigenvalues (diagonal)
    eigenvalues = [A_work[i, i] for i in 1:n]
    
    return EigenResult(eigenvalues, Matrix{Float64}(I, n, n))
end

"""
    eig_symmetric(A::Matrix{Float64}) -> EigenResult

Eigenvalue computation for symmetric matrices using Jacobi iteration.

# Example
```julia
A = [2.0 1; 1 2]
result = eig_symmetric(A)
println("Eigenvalues: ", result.values)
```
"""
function eig_symmetric(A::Matrix{Float64})::EigenResult
    n = size(A, 1)
    
    # Initialize eigenvectors as identity
    V = Matrix{Float64}(I, n, n)
    A_work = copy(A)
    
    max_iter = 100
    tol = 1e-10
    
    for _ in 1:max_iter
        # Find largest off-diagonal element
        max_val = 0.0
        p, q = 1, 2
        for i in 1:n-1
            for j in i+1:n
                if abs(A_work[i, j]) > max_val
                    max_val = abs(A_work[i, j])
                    p, q = i, j
                end
            end
        end
        
        if max_val < tol
            break
        end
        
        # Jacobi rotation
        theta = (A_work[q, q] - A_work[p, p]) / (2 * A_work[p, q])
        t = sign(theta) / (abs(theta) + sqrt(1 + theta^2))
        
        c = 1 / sqrt(1 + t^2)
        s = t * c
        
        # Apply rotation to A
        a_pp = A_work[p, p]
        a_qq = A_work[q, q]
        a_pq = A_work[p, q]
        
        A_work[p, p] = c^2 * a_pp - 2c * s * a_pq + s^2 * a_qq
        A_work[q, q] = s^2 * a_pp + 2c * s * a_pq + c^2 * a_qq
        A_work[p, q] = 0
        A_work[q, p] = 0
        
        for i in 1:n
            if i != p && i != q
                a_ip = A_work[i, p]
                a_iq = A_work[i, q]
                A_work[i, p] = c * a_ip - s * a_iq
                A_work[p, i] = A_work[i, p]
                A_work[i, q] = s * a_ip + c * a_iq
                A_work[q, i] = A_work[i, q]
            end
        end
        
        # Apply rotation to V
        for i in 1:n
            v_ip = V[i, p]
            v_iq = V[i, q]
            V[i, p] = c * v_ip - s * v_iq
            V[i, q] = s * v_ip + c * v_iq
        end
    end
    
    # Extract eigenvalues and eigenvectors
    eigenvalues = [A_work[i, i] for i in 1:n]
    
    # Sort by eigenvalue
    perm = sortperm(eigenvalues, rev=true)
    eigenvalues = eigenvalues[perm]
    V = V[:, perm]
    
    return EigenResult(eigenvalues, V)
end

# ============================================================================
# SVD (Singular Value Decomposition)
# ============================================================================

"""
    svd_jacobi(A::Matrix{Float64}; max_iter::Int=100, tol::Float64=1e-10) -> SVDResult

SVD using one-sided Jacobi algorithm.

Computes A = U * Σ * V^T where U and V are orthogonal, Σ is diagonal.

# Arguments
- `A::Matrix{Float64}`: Input matrix (m × n, m ≥ n for thin SVD)

# Returns
- `SVDResult` with U (m × n), S (n), V (n × n)

# Example
```julia
A = rand(5, 3)
U, S, V = svd_jacobi(A)
A_reconstructed = U * diagm(S) * V'
```
"""
function svd_jacobi(A::Matrix{Float64}; 
                    max_iter::Int=100, 
                    tol::Float64=1e-10)::SVDResult
    m, n = size(A)
    
    # Work on transpose for column-wise Jacobi
    A_work = copy(A')
    V = Matrix{Float64}(I, n, n)
    
    for iteration in 1:max_iter
        # Check convergence
        max_off = 0.0
        for i in 1:n-1
            for j in i+1:n
                g = A_work[:, i]' * A_work[:, j]
                max_off = max(max_off, abs(g))
            end
        end
        
        if max_off < tol
            break
        end
        
        # Sweep through all pairs
        for p in 1:n-1
            for q in p+1:n
                # Compute rotation parameters
                x_col = A_work[:, p]
                y_col = A_work[:, q]
                
                alpha = dot(x_col, x_col)
                beta = dot(y_col, y_col)
                gamma = dot(x_col, y_col)
                
                if abs(gamma) < eps(Float64)
                    continue
                end
                
                zeta = (beta - alpha) / (2 * gamma)
                t = sign(zeta) / (abs(zeta) + sqrt(1 + zeta^2))
                c = 1 / sqrt(1 + t^2)
                s = t * c
                
                # Apply rotation to columns
                A_work[:, p] = c * x_col - s * y_col
                A_work[:, q] = s * x_col + c * y_col
                
                # Apply rotation to V
                vp = V[:, p]
                vq = V[:, q]
                V[:, p] = c * vp - s * vq
                V[:, q] = s * vp + c * vq
            end
        end
    end
    
    # Compute singular values from column norms
    S = [norm(A_work[:, i]) for i in 1:n]
    
    # Normalize columns to get U
    U = zeros(Float64, m, n)
    for i in 1:n
        if S[i] > eps(Float64)
            U[:, i] = A_work[:, i] / S[i]
        else
            U[:, i] = A_work[:, i]
        end
    end
    
    return SVDResult(U, S, V)
end

"""
    svd_one_sided(A::Matrix{Float64}; tol::Float64=1e-10) -> SVDResult

Alternative SVD using one-sided Jacobi on A * A^T or A^T * A.

More efficient for very tall or very wide matrices.
"""
function svd_one_sided(A::Matrix{Float64}; tol::Float64=1e-10)::SVDResult
    m, n = size(A)
    
    if m >= n
        # Work with A^T * A (smaller matrix)
        B = A' * A
        result = eig_symmetric(B)
        
        # Singular values
        S = sqrt.(max.(real.(result.values), 0.0))
        
        # V from eigenvectors
        V = real.(result.vectors)
        
        # Compute U = A * V / S
        U = zeros(Float64, m, n)
        for i in 1:n
            if S[i] > eps(Float64)
                U[:, i] = A * V[:, i] / S[i]
            end
        end
    else
        # Work with A * A^T (smaller matrix)
        B = A * A'
        result = eig_symmetric(B)
        
        # Singular values
        S = sqrt.(max.(real.(result.values), 0.0))
        
        # U from eigenvectors
        U = real.(result.vectors)
        
        # Compute V = A^T * U / S
        V = zeros(Float64, n, n)
        for i in 1:n
            if S[i] > eps(Float64)
                V[:, i] = A' * U[:, i] / S[i]
            end
        end
    end
    
    # Sort by singular value
    perm = sortperm(S, rev=true)
    S = S[perm]
    U = U[:, perm]
    V = V[:, perm]
    
    return SVDResult(U, S, V)
end

# ============================================================================
# Matrix Inverse and Determinant
# ============================================================================

"""
    matrix_inverse(A::Matrix{Float64}) -> Matrix{Float64}

Compute matrix inverse using LU decomposition.

# Example
```julia
A = [4.0 2; 3 2]
A_inv = matrix_inverse(A)
@assert norm(A * A_inv - I) < 1e-10
```
"""
function matrix_inverse(A::Matrix{Float64})::Matrix{Float64}
    n = size(A, 1)
    lu = lu_decomposition(A)
    
    # Solve for each column of identity
    A_inv = zeros(Float64, n, n)
    e = zeros(n)
    
    for i in 1:n
        e[i] = 1.0
        A_inv[:, i] = lu_solve(lu, e)
        e[i] = 0.0
    end
    
    return A_inv
end

"""
    matrix_determinant(A::Matrix{Float64}) -> Float64

Compute determinant using LU decomposition.

det(A) = det(P) * det(L) * det(U) = ±prod(diag(U))
"""
function matrix_determinant(A::Matrix{Float64})::Float64
    lu = lu_decomposition(A)
    
    # Count row swaps to determine sign
    n_swaps = sum(lu.pivots .!= 1:length(lu.pivots))
    sign_factor = iseven(n_swaps) ? 1.0 : -1.0
    
    # Product of diagonal elements of U
    det_val = sign_factor
    for i in 1:min(size(A)...)
        det_val *= lu.U[i, i]
    end
    
    return det_val
end

"""
    condition_number(A::Matrix{Float64}; p::Symbol=:2) -> Float64

Compute condition number of matrix.

# Arguments
- `A`: Input matrix
- `p`: Norm type (`:1`, `:2`, `:inf`)

# Example
```julia
A = [1.0 2; 3 4]
cond = condition_number(A)
```
"""
function condition_number(A::Matrix{Float64}; p::Symbol=:2)::Float64
    if p == :1
        return norm_l1(A) * norm_l1(matrix_inverse(A))
    elseif p == :inf
        return norm_inf(A) * norm_inf(matrix_inverse(A))
    else  # :2
        svd_res = svd_jacobi(A)
        return maximum(svd_res.S) / minimum(svd_res.S)
    end
end

# ============================================================================
# Matrix Norms
# ============================================================================

"""
    norm_l1(A::Matrix{Float64}) -> Float64

L1 matrix norm (maximum column sum).

‖A‖₁ = max_j Σ_i |a_ij|
"""
function norm_l1(A::Matrix{Float64})::Float64
    return maximum(sum(abs.(A), dims=1))
end

"""
    norm_l2(A::Matrix{Float64}) -> Float64

L2 matrix norm (spectral norm).

‖A‖₂ = σ_max (largest singular value)
"""
function norm_l2(A::Matrix{Float64})::Float64
    svd_res = svd_jacobi(A)
    return maximum(svd_res.S)
end

"""
    norm_frobenius(A::Matrix{Float64}) -> Float64

Frobenius norm.

‖A‖_F = sqrt(Σ_i Σ_j a_ij²)
"""
function norm_frobenius(A::Matrix{Float64})::Float64
    return sqrt(sum(abs2.(A)))
end

"""
    norm_inf(A::Matrix{Float64}) -> Float64

Infinity matrix norm (maximum row sum).

‖A‖_∞ = max_i Σ_j |a_ij|
"""
function norm_inf(A::Matrix{Float64})::Float64
    return maximum(sum(abs.(A), dims=2))
end

# ============================================================================
# Iterative Linear Solver
# ============================================================================

"""
    solve_iterative(A::Matrix{Float64}, b::Vector{Float64}; 
                    tol::Float64=1e-10, 
                    max_iter::Int=1000,
                    method::Symbol=:cg) -> Vector{Float64}

Iterative solver for linear systems.

# Arguments
- `A`: Coefficient matrix (symmetric positive definite for CG)
- `b`: Right-hand side
- `tol`: Convergence tolerance
- `max_iter`: Maximum iterations
- `method`: `:cg` (conjugate gradient) or `:jacobi` or `:gauss_seidel`

# Example
```julia
A = [4.0 1; 1 3]
b = [1.0, 2.0]
x = solve_iterative(A, b, method=:cg)
```
"""
function solve_iterative(A::Matrix{Float64}, b::Vector{Float64}; 
                         tol::Float64=1e-10, 
                         max_iter::Int=1000,
                         method::Symbol=:cg)::Vector{Float64}
    if method == :cg
        return _cg_iterative(A, b, tol, max_iter)
    elseif method == :jacobi
        return _jacobi_iterative(A, b, tol, max_iter)
    elseif method == :gauss_seidel
        return _gauss_seidel(A, b, tol, max_iter)
    else
        error("Unknown iterative method: $method")
    end
end

function _cg_iterative(A::Matrix{Float64}, b::Vector{Float64}, 
                       tol::Float64, max_iter::Int)::Vector{Float64}
    n = length(b)
    x = zeros(Float64, n)
    
    r = b - A * x
    p = copy(r)
    rsold = dot(r, r)
    
    for _ in 1:max_iter
        Ap = A * p
        alpha = rsold / dot(p, Ap)
        x = x + alpha * p
        r = r - alpha * Ap
        
        rsnew = dot(r, r)
        if sqrt(rsnew) < tol
            break
        end
        
        p = r + (rsnew / rsold) * p
        rsold = rsnew
    end
    
    return x
end

function _jacobi_iterative(A::Matrix{Float64}, b::Vector{Float64}, 
                           tol::Float64, max_iter::Int)::Vector{Float64}
    n = length(b)
    x = zeros(Float64, n)
    
    D = diag(A)
    R = A - diagm(D)
    
    for _ in 1:max_iter
        x_new = (b - R * x) ./ D
        if norm(x_new - x) < tol
            break
        end
        x = x_new
    end
    
    return x
end

function _gauss_seidel(A::Matrix{Float64}, b::Vector{Float64}, 
                      tol::Float64, max_iter::Int)::Vector{Float64}
    n = length(b)
    x = zeros(Float64, n)
    
    for _ in 1:max_iter
        x_old = copy(x)
        for i in 1:n
            sum_val = 0.0
            for j in 1:n
                if j != i
                    sum_val += A[i, j] * x[j]
                end
            end
            x[i] = (b[i] - sum_val) / A[i, i]
        end
        
        if norm(x - x_old) < tol
            break
        end
    end
    
    return x
end

# ============================================================================
# Utilities
# ============================================================================

"""
    tridiagonal_solve(a::Vector{Float64}, b::Vector{Float64}, c::Vector{Float64}, 
                      d::Vector{Float64}) -> Vector{Float64}

Solve tridiagonal system Ax = d where A has diagonals a, b, c.

Uses Thomas algorithm (LU decomposition for tridiagonals).
"""
function tridiagonal_solve(a::Vector{Float64}, b::Vector{Float64}, 
                           c::Vector{Float64}, d::Vector{Float64})::Vector{Float64}
    n = length(d)
    cp = zeros(Float64, n)
    dp = zeros(Float64, n)
    x = zeros(Float64, n)
    
    # Forward elimination
    cp[1] = c[1] / b[1]
    dp[1] = d[1] / b[1]
    
    for i in 2:n
        m = b[i] - a[i] * cp[i-1]
        cp[i] = i < n ? c[i] / m : 0.0
        dp[i] = (d[i] - a[i] * dp[i-1]) / m
    end
    
    # Back substitution
    x[n] = dp[n]
    for i in n-1:-1:1
        x[i] = dp[i] - cp[i] * x[i+1]
    end
    
    return x
end

"""
    banded_solve(A::Matrix{Float64}, b::Vector{Float64}, p::Int, q::Int) -> Vector{Float64}

Solve banded linear system with p sub-diagonals and q super-diagonals.
"""
function banded_solve(A::Matrix{Float64}, b::Vector{Float64}, 
                      p::Int, q::Int)::Vector{Float64}
    n = length(b)
    x = zeros(Float64, n)
    
    # Gaussian elimination for banded systems
    for k in 1:n
        # Pivot
        pivot = A[k, k]
        if abs(pivot) < eps(Float64)
            error("Zero pivot encountered")
        end
        
        # Eliminate
        for i in k+1:min(k+p, n)
            factor = A[i, k] / pivot
            for j in k:min(k+q, n)
                A[i, j] -= factor * A[k, j]
            end
            b[i] -= factor * b[k]
        end
    end
    
    # Back substitution
    for i in n:-1:1
        x[i] = b[i]
        for j in i+1:min(i+q, n)
            x[i] -= A[i, j] * x[j]
        end
        x[i] /= A[i, i]
    end
    
    return x
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_matrix_ops()
    println("Running MatrixOps module tests...")
    
    # Test LU decomposition
    A = [4.0 3 2; 6 3 2; 3 2 5]
    lu = lu_decomposition(A)
    @assert norm(lu.L * lu.U - lu.P * A) < 1e-10
    b = [1.0, 2.0, 3.0]
    x = lu_solve(lu, b)
    @assert norm(A * x - b) < 1e-8
    println("✓ LU decomposition")
    
    # Test QR decomposition
    B = rand(5, 3)
    qr = qr_gram_schmidt(B)
    @assert norm(qr.Q * qr.R - B) < 1e-10
    @assert norm(qr.Q' * qr.Q - I(3)) < 1e-10
    println("✓ QR decomposition (Gram-Schmidt)")
    
    # Test Cholesky
    C = [4.0 2; 2 3]
    @assert is_positive_definite(C)
    L = cholesky_decomposition(C)
    @assert norm(L * L' - C) < 1e-10
    println("✓ Cholesky decomposition")
    
    # Test eigenvalues (symmetric)
    D = [2.0 1 0; 1 2 1; 0 1 2]
    eig = eig_symmetric(D)
    @assert norm(sort(eig.values) - [1, 2, 3]) < 1e-6
    println("✓ Eigenvalue computation")
    
    # Test SVD
    E = rand(5, 3)
    svd_res = svd_jacobi(E)
    @assert norm(svd_res.U * diagm(svd_res.S) * svd_res.V' - E) < 1e-8
    println("✓ SVD")
    
    # Test matrix inverse
    F = [4.0 2; 3 2]
    F_inv = matrix_inverse(F)
    @assert norm(F * F_inv - I) < 1e-10
    println("✓ Matrix inverse")
    
    # Test determinant
    @assert abs(matrix_determinant(F) - 2.0) < 1e-10
    println("✓ Determinant")
    
    # Test norms
    G = [1.0 2; 3 4]
    @assert abs(norm_l1(G) - 7.0) < 1e-10
    @assert abs(norm_frobenius(G) - sqrt(30)) < 1e-10
    println("✓ Matrix norms")
    
    # Test iterative solver
    H = [4.0 1; 1 3]
    y = [1.0, 2.0]
    x_cg = solve_iterative(H, y, method=:cg)
    @assert norm(H * x_cg - y) < 1e-8
    println("✓ Iterative solver")
    
    # Test tridiagonal solver
    a = [0.0, -1.0, -1.0]
    b_diag = [2.0, 2.0, 2.0]
    c = [-1.0, -1.0, 0.0]
    d = [1.0, 1.0, 1.0]
    x_td = tridiagonal_solve(a, b_diag, c, d)
    @assert norm(a .* [0; x_td[1:2]] + b_diag .* x_td + c .* [x_td[2:3]; 0] - d) < 1e-8
    println("✓ Tridiagonal solver")
    
    println("All MatrixOps tests passed!")
end

end # module MatrixOps
